export type Named = { readonly name: string; readonly value: string }

export const pairRows = (value: string): readonly Named[] => {
  try {
    const parsed: unknown = JSON.parse(value)
    if (!Array.isArray(parsed)) return []
    return parsed.flatMap((each: unknown) =>
      typeof each === "object" && each !== null && "name" in each && "value" in each
        ? [{ name: String(each.name), value: String(each.value) }]
        : [],
    )
  } catch {
    return []
  }
}

export const keyedRows = (rows: readonly Named[]) => rows.map((row, at) => ({ row, at, key: `row-${at}` }))

export const written = (rows: readonly Named[]): string => JSON.stringify(rows)

export const filledRows = (value: string): readonly Named[] =>
  pairRows(value).filter((row) => row.name !== "" || row.value !== "")

export const repeatedName = (value: string): string | null => {
  const seen = new Set<string>()
  for (const { name } of filledRows(value)) {
    const trimmed = name.trim()
    if (trimmed !== "" && seen.has(trimmed)) return trimmed
    seen.add(trimmed)
  }
  return null
}

const LINE = /^(?:export\s+)?([A-Za-z_][A-Za-z0-9_.-]*)\s*=(.*)$/

const unquoted = (text: string) => {
  const trimmed = text.trim()
  const quoted = /^(["'])(.*)\1$/.exec(trimmed)
  return quoted ? (quoted[2] ?? "") : trimmed
}

export const envLines = (text: string): readonly Named[] =>
  text.split(/\r?\n/).flatMap((line) => {
    const found = LINE.exec(line.trim())
    return found ? [{ name: found[1] ?? "", value: unquoted(found[2] ?? "") }] : []
  })

export const pasted = (value: string, at: number, rows: readonly Named[]): string => {
  const before = pairRows(value)
  const kept = before[at]
  const emptied = kept !== undefined && kept.name === "" && kept.value === ""
  const into = emptied ? at : at + 1
  return written([...before.slice(0, into), ...rows, ...before.slice(emptied ? at + 1 : into)])
}
