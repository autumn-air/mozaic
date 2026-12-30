import type { Form, FormField, NumberRange, Picks, Slider } from "../generated/mozaic_ui.ts"
import { type Bounds, typedNumber } from "./kit/steps.ts"
import { filledRows, repeatedName } from "./pairsField.ts"
import { SWATCHES } from "./swatches.ts"

export type Values = Readonly<Record<string, string>>

export const startingValues = (form: Form): Values =>
  Object.fromEntries(form.fields.map(({ name, value }) => [name, value]))

export const draftKey = (stream: string, block: string, form: Form): string =>
  [stream, block, ...form.buttons.slice(0, 1).map(({ request, payload }) => `${request} ${payload}`)].join("\n")

export type Draft = { readonly values: Values; readonly sentFrom: Values | null }

export const draftValues = (draft: Draft | null, form: Form): Values | null => {
  if (draft === null) return null
  const { values, sentFrom } = draft
  const now = startingValues(form)
  const changedSince = sentFrom !== null && Object.entries(now).some(([name, value]) => sentFrom[name] !== value)
  return changedSince ? null : values
}

export const pickedValues = (value: string): readonly string[] => {
  try {
    const parsed: unknown = JSON.parse(value)
    return Array.isArray(parsed) ? parsed.filter((each): each is string => typeof each === "string") : []
  } catch {
    return []
  }
}

export const toggledValues = (picks: Picks, chosen: readonly string[], option: string): readonly string[] => {
  if (!picks.many) return [option]
  const was = new Set(chosen)
  if (was.has(option)) was.delete(option)
  else was.add(option)
  return picks.options.map((each) => each.value).filter((each) => was.has(each))
}

export const toggled = (picks: Picks, value: string, option: string): string => {
  const chosen = pickedValues(value)
  if (!picks.many && chosen.includes(option)) return "[]"
  return JSON.stringify(toggledValues(picks, chosen, option))
}

export const currentValue = ({ name, value }: FormField, values: Values): string => values[name] ?? value

export const rangeBounds = ({ min, max, step }: NumberRange): Bounds => ({
  min: min ?? null,
  max: max ?? null,
  step: step ?? 1,
})

export const numberValue = (range: NumberRange, value: string): number => typedNumber(rangeBounds(range), value) ?? 0

export const sliderValue = ({ min, max }: Slider, value: string): number => {
  const typed = Number(value)
  return value.trim() === "" || !Number.isFinite(typed) ? min : Math.min(max, Math.max(min, typed))
}

const HEX = /^#[0-9a-f]{6}$/i

const colorSent = (palette: readonly string[] | null, value: string) =>
  HEX.test(value) || (palette ?? SWATCHES).includes(value) ? value : undefined

const sent = ({ input }: FormField, value: string): unknown => {
  if (input._tag === "picks")
    return pickedValues(value).filter((each) => input.options.some((option) => option.value === each))
  if (input._tag === "number") return numberValue(input, value)
  if (input._tag === "toggle") return value === "true"
  if (input._tag === "list") return pickedValues(value)
  if (input._tag === "pairs") return filledRows(value)
  if (input._tag === "moment") return value === "" ? undefined : Number(value)
  if (input._tag === "slider") return sliderValue(input, value)
  if (input._tag === "color") return colorSent(input.palette, value)
  return value
}

export const formPayload = (form: Form, payload: string, values: Values): string =>
  JSON.stringify({
    ...JSON.parse(payload),
    ...Object.fromEntries(form.fields.map((field) => [field.name, sent(field, currentValue(field, values))])),
  })

export const previewPayload = (form: Form, values: Values): string | null =>
  form.preview === null ? null : formPayload(form, form.preview.payload, values)

const KEPT: ReadonlySet<string> = new Set(["choice", "number", "toggle", "path", "combo", "slider", "color"])

export const afterSending = (form: Form, values: Values): Values =>
  Object.fromEntries(
    form.fields.filter(({ input }) => KEPT.has(input._tag)).map((field) => [field.name, currentValue(field, values)]),
  )

const fieldValue = (form: Form, name: string) => form.fields.find((field) => field.name === name)?.value

export const offWhy = (form: Form, values: Values, request: string): string | null =>
  (form.off ?? []).find(
    (off) => off.request === request && (values[off.field] ?? fieldValue(form, off.field)) === off.value,
  )?.why ?? null

export const unsendable = (form: Form, values: Values): string | null => {
  for (const field of form.fields) {
    if (field.input._tag !== "pairs") continue
    const repeated = repeatedName(currentValue(field, values))
    if (repeated !== null) return `${repeated} is used twice in ${field.label}`
  }
  return null
}

export const mainLast = <T>(buttons: readonly T[]): readonly T[] => [...buttons].reverse()
