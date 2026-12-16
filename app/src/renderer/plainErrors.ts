type Rule = readonly [RegExp, (found: RegExpMatchArray) => string]

const PLAIN_SENTENCE = /^[A-Za-z][^\n:/\\`(){}]{2,70}$/

const named = (stream: string) => stream.replace(/^mozaic:/, "").replace(/^fixture:/, "")

const RULES: readonly Rule[] = [
  [/^(\S+) stopped\b/, ([, stream = ""]) => `The ${named(stream)} extension stopped`],
  [/out of fuel|wasm trap|unreachable/i, () => "An extension ran into trouble"],
  [
    /(?:creat|mak|add)\w*[^\n]{0,40}workspace|workspace[^\n]{0,40}(?:creat|new\b)/i,
    () => "Couldn't make the workspace",
  ],
  [/(?:clos|remov|delet)\w*[^\n]{0,40}workspace/i, () => "Couldn't close the workspace"],
  [/no such file|ENOENT|(?:doesn't|does not) exist|not found/i, () => "Couldn't find that file or folder"],
  [/permission denied|EACCES|not permitted/i, () => "Mozaic isn't allowed to do that"],
  [/already exists|EEXIST/i, () => "That already exists"],
  [/timed out|timeout/i, () => "That took too long"],
  [
    /connection (?:closed|lost|refused|reset)|disconnected|broken pipe/i,
    () => "Lost touch with Mozaic's background process",
  ],
]

const stripped = (raw: string) => raw.trim().replace(/^Error:\s*/, "")

export const isPlain = (raw: string) =>
  PLAIN_SENTENCE.test(stripped(raw)) && !RULES.some(([pattern]) => pattern.test(raw))

export const plainLine = (raw: string, label?: string | undefined): string => {
  const text = stripped(raw)
  for (const [pattern, line] of RULES) {
    const found = text.match(pattern)
    if (found) return line(found)
  }
  if (PLAIN_SENTENCE.test(text)) return `${text.charAt(0).toUpperCase()}${text.slice(1)}`
  return label ? `${label} didn't work` : "That didn't work"
}
