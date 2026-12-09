const STRIPPED_COMMENTS = /\/\*[\s\S]*?\*\//g
const DECLARATION =
  /(?:^|[;{\s])(padding(?:-[a-z]+)*|margin(?:-[a-z]+)*|gap|row-gap|column-gap|border(?:-[a-z]+)*-radius|box-shadow|z-index|font-size)\s*:\s*([^;{}]+)/g
const VARIABLE_USE = /var\([^()]*\)/g
const RAW_PIXELS = /(?<![\w.-])(?:\d*\.\d+|[1-9]\d*)px\b/
const RAW_LAYER = /(?<![\w.-])-?[1-9]\d*(?![\w.])/

export type Finding = {
  readonly line: number
  readonly property: string
  readonly value: string
}

const withoutVariables = (value: string) => {
  let plain = value
  for (let again = plain.replace(VARIABLE_USE, ""); again !== plain; again = plain.replace(VARIABLE_USE, "")) {
    plain = again
  }
  return plain
}

const isRaw = (property: string, value: string) => {
  const plain = withoutVariables(value)
  return property === "z-index" ? RAW_LAYER.test(plain) : RAW_PIXELS.test(plain)
}

const lineOf = (css: string, at: number) => css.slice(0, at).split("\n").length

export const rawValues = (css: string): Finding[] => {
  const blanked = css.replace(STRIPPED_COMMENTS, (comment) => comment.replace(/[^\n]/g, " "))
  return [...blanked.matchAll(DECLARATION)].flatMap((match) => {
    const [whole, property = "", value = ""] = match
    if (!isRaw(property, value)) return []
    return [{ line: lineOf(blanked, (match.index ?? 0) + whole.length - value.length), property, value: value.trim() }]
  })
}

export type Baseline = { readonly [file: string]: number }

export type Verdict = {
  readonly refused: readonly string[]
  readonly lowered: readonly string[]
}

export const judge = (
  kit: ReadonlyMap<string, readonly Finding[]>,
  counts: ReadonlyMap<string, number>,
  baseline: Baseline,
): Verdict => {
  const refused = [...kit].flatMap(([file, found]) =>
    found.map(({ line, property, value }) => `${file}:${line}: ${property}: ${value} (use a token)`),
  )
  const grown = [...counts].flatMap(([file, count]) => {
    const allowed = baseline[file] ?? 0
    return count > allowed
      ? [`${file} has ${count} raw values for spacing, radius, shadow, z-index, and font size, up from ${allowed}`]
      : []
  })
  const lowered = [...counts].flatMap(([file, count]) => {
    const allowed = baseline[file] ?? 0
    return count < allowed ? [`${file}: ${allowed} to ${count}`] : []
  })
  return { refused: [...refused, ...grown], lowered }
}
