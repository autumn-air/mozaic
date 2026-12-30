import { fieldKey } from "@mozaic/wit-json"
import { Option, Schema } from "effect"

type Choice = { readonly value: string; readonly name: string }

type Field = { readonly key: string; readonly name: string; readonly shape: Shape }

type Notes = { readonly doc?: string; readonly unit?: string }

export type Shape = Notes &
  (
    | { readonly kind: "switch" }
    | {
        readonly kind: "number"
        readonly whole: boolean
        readonly wide: boolean
        readonly min?: number
        readonly max?: number
      }
    | { readonly kind: "text" }
    | { readonly kind: "choice"; readonly options: readonly Choice[] }
    | { readonly kind: "group"; readonly fields: readonly Field[] }
    | { readonly kind: "optional"; readonly of: Shape }
    | { readonly kind: "list"; readonly of: Shape }
    | { readonly kind: "other" }
  )

const Inner = Schema.suspend((): Schema.Codec<Shape> => ShapeSchema)

const noted = { doc: Schema.optionalKey(Schema.String), unit: Schema.optionalKey(Schema.String) }

const ShapeSchema = Schema.Union([
  Schema.Struct({ kind: Schema.Literal("switch"), ...noted }),
  Schema.Struct({
    kind: Schema.Literal("number"),
    whole: Schema.Boolean,
    wide: Schema.Boolean,
    min: Schema.optionalKey(Schema.Number),
    max: Schema.optionalKey(Schema.Number),
    ...noted,
  }),
  Schema.Struct({ kind: Schema.Literal("text"), ...noted }),
  Schema.Struct({
    kind: Schema.Literal("choice"),
    options: Schema.Array(Schema.Struct({ value: Schema.String, name: Schema.String })),
    ...noted,
  }),
  Schema.Struct({
    kind: Schema.Literal("group"),
    fields: Schema.Array(Schema.Struct({ key: Schema.String, name: Schema.String, shape: Inner })),
    ...noted,
  }),
  Schema.Struct({ kind: Schema.Literal("optional"), of: Inner, ...noted }),
  Schema.Struct({ kind: Schema.Literal("list"), of: Inner, ...noted }),
  Schema.Struct({ kind: Schema.Literal("other"), ...noted }),
])

export const decodeShape = Schema.decodeUnknownSync(Schema.fromJsonString(ShapeSchema))

export const decodeValues = Schema.decodeUnknownSync(Schema.fromJsonString(Schema.Unknown))

export type SettingRow = {
  readonly pkg: string
  readonly key: readonly string[]
  readonly section: string
  readonly label: string
  readonly doc: string
  readonly unit: string | null
  readonly shape: Shape
  readonly value: unknown
  readonly changed: boolean
}

export type Section = { readonly title: string; readonly doc: string; readonly rows: readonly SettingRow[] }

export const spoken = (name: string) => {
  const words = name
    .replaceAll("-", " ")
    .replace(/\bmozaic\b/g, "Mozaic")
    .replace(/\bmacos\b/g, "macOS")
  return words.charAt(0).toUpperCase() + words.slice(1)
}

export const at = (value: unknown, key: string): unknown =>
  typeof value === "object" && value !== null ? (value as Record<string, unknown>)[key] : undefined

export const named = <A, I>(schema: Schema.Codec<A, I>, values: unknown, name: string | null, otherwise: A): A =>
  name === null
    ? otherwise
    : Option.getOrElse(Schema.decodeUnknownOption(schema)(at(values, fieldKey(name))), () => otherwise)

type Within = { readonly key: readonly string[]; readonly names: readonly string[] }

export const rowsOf = (
  pkg: string,
  shape: Shape,
  values: unknown,
  defaults: unknown,
  within: Within = { key: [], names: [] },
): readonly SettingRow[] =>
  shape.kind === "group"
    ? shape.fields.flatMap((field) =>
        field.shape.kind === "group"
          ? rowsOf(pkg, field.shape, at(values, field.key), at(defaults, field.key), {
              key: [...within.key, field.key],
              names: [...within.names, field.name],
            })
          : [
              {
                pkg,
                key: [...within.key, field.key],
                section: within.names.map(spoken).join(" › "),
                label: spoken(field.name),
                doc: field.shape.doc ?? "",
                unit: field.shape.unit ?? null,
                shape: field.shape,
                value: at(values, field.key),
                changed: JSON.stringify(at(values, field.key)) !== JSON.stringify(at(defaults, field.key)),
              },
            ],
      )
    : []

export const sectionDocs = (shape: Shape, names: readonly string[] = []): ReadonlyMap<string, string> =>
  shape.kind === "group"
    ? new Map(
        shape.fields.flatMap((field) =>
          field.shape.kind === "group"
            ? [
                [[...names, field.name].map(spoken).join(" › "), field.shape.doc ?? ""] as const,
                ...sectionDocs(field.shape, [...names, field.name]),
              ]
            : [],
        ),
      )
    : new Map()

export const sectioned = (rows: readonly SettingRow[], docs: ReadonlyMap<string, string>): readonly Section[] => {
  const sections: { title: string; doc: string; rows: SettingRow[] }[] = []
  for (const row of [...rows].sort((one, other) => (one.section === "" ? 0 : 1) - (other.section === "" ? 0 : 1))) {
    const last = sections.find(({ title }) => title === row.section)
    if (last) last.rows.push(row)
    else sections.push({ title: row.section, doc: docs.get(row.section) ?? "", rows: [row] })
  }
  return sections
}

const keyWords = (key: readonly string[]) => {
  const written = key.map((part) => part.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`))
  return `${written.join(".")} ${written.join(" ").replaceAll("-", " ")}`
}

export const matching = (rows: readonly SettingRow[], query: string) => {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  return rows.filter((row) => {
    const searched = `${row.pkg} ${row.section} ${row.label} ${row.doc} ${keyWords(row.key)}`.toLowerCase()
    return words.every((word) => searched.includes(word))
  })
}

const SPANS = [
  ["h", 3600],
  ["m", 60],
  ["s", 1],
] as const

export const durationText = (value: number, unit: string) => {
  if (unit === "milliseconds") return value % 1000 === 0 && value > 0 ? `${value / 1000}s` : `${value}ms`
  if (value === 0) return "0s"
  let left = value
  const parts: string[] = []
  for (const [name, size] of SPANS) {
    if (left >= size) {
      parts.push(`${Math.floor(left / size)}${name}`)
      left %= size
    }
  }
  return parts.join(" ")
}

const UNIT_SECONDS: Record<string, number> = { h: 3600, m: 60, s: 1, ms: 0.001 }

export const durationValue = (text: string, unit: string) => {
  const parts = [
    ...text
      .trim()
      .toLowerCase()
      .matchAll(/(\d+(?:\.\d+)?)\s*(ms|h|m|s)?/g),
  ]
  const rest = text
    .trim()
    .toLowerCase()
    .replaceAll(/(\d+(?:\.\d+)?)\s*(ms|h|m|s)?/g, "")
    .trim()
  if (parts.length === 0 || rest !== "") throw new Error(`“${text}” isn't a time, like 10s, 2m, or 1h 30m`)
  const fallback = unit === "milliseconds" ? "ms" : "s"
  const seconds = parts.reduce(
    (sum, [, amount, name]) => sum + Number(amount) * (UNIT_SECONDS[name ?? fallback] ?? 1),
    0,
  )
  return Math.round(unit === "milliseconds" ? seconds * 1000 : seconds)
}

export const isDuration = (unit: string | null) => unit === "seconds" || unit === "milliseconds"

export const typed = (shape: Shape, text: string, unit: string | null = null): unknown => {
  if (shape.kind === "optional") return text.trim() === "" ? null : typed(shape.of, text, unit)
  if (shape.kind !== "number") return text
  if (isDuration(unit)) return durationValue(text, unit ?? "seconds")
  const number = Number(text.trim())
  if (text.trim() === "" || !Number.isFinite(number) || (shape.whole && !Number.isInteger(number))) {
    throw new Error(`“${text}” isn't ${shape.whole ? "a whole number" : "a number"}`)
  }
  return shape.wide ? String(number) : number
}

export const shownText = (value: unknown, unit: string | null) => {
  if (value === null || value === undefined) return ""
  if (isDuration(unit) && typeof value === "number") return durationText(value, unit ?? "seconds")
  return String(value)
}

export const unset = (value: unknown) =>
  value === null ||
  value === undefined ||
  (Array.isArray(value) ? value.length === 0 : typeof value === "object" && Object.keys(value).length === 0)

export const extensionName = (pkg: string) => spoken(pkg.split(":").at(-1) ?? pkg)
