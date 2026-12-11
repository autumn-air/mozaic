export type Pair = { readonly name: string; readonly value: string }

export const pairOf = (line: string): Pair => {
  const at = line.indexOf("=")
  return at < 0
    ? { name: line.trim(), value: "" }
    : { name: line.slice(0, at).trim(), value: line.slice(at + 1).trim() }
}

export const lineOf = ({ name, value }: Pair) => `${name.trim()} = ${value.trim()}`

export const withPair = (lines: readonly string[], at: number, pair: Pair): readonly string[] =>
  at >= lines.length ? [...lines, lineOf(pair)] : lines.map((line, index) => (index === at ? lineOf(pair) : line))

export const withoutPair = (lines: readonly string[], at: number): readonly string[] =>
  lines.filter((_, index) => index !== at)

export const keyedPairs = (lines: readonly string[]) => {
  const seen = new Map<string, number>()
  return lines.map((line) => {
    const pair = pairOf(line)
    const count = seen.get(pair.name) ?? 0
    seen.set(pair.name, count + 1)
    return { key: `${pair.name}:${count}`, pair }
  })
}
