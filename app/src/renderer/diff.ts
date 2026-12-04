export type DiffLine = {
  kind: "context" | "add" | "remove"
  old: number | null
  new: number | null
  text: string
}

export type Hunk = {
  oldStart: number
  oldLines: number
  newStart: number
  newLines: number
  lines: DiffLine[]
}

export type Pair = { left: DiffLine | null; right: DiffLine | null }

const hunkHeader = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/

export const hunks = (patch: string): Hunk[] => {
  const parsed: Hunk[] = []
  let old = 0
  let now = 0
  for (const line of patch.split("\n")) {
    const header = hunkHeader.exec(line)
    if (header) {
      const [, oldStart = "0", oldLines = "1", newStart = "0", newLines = "1"] = header
      parsed.push({
        oldStart: Number(oldStart),
        oldLines: Number(oldLines),
        newStart: Number(newStart),
        newLines: Number(newLines),
        lines: [],
      })
      old = Number(oldStart)
      now = Number(newStart)
      continue
    }
    const hunk = parsed.at(-1)
    if (!hunk || line === "" || line.startsWith("\\")) continue
    const text = line.slice(1)
    if (line.startsWith("+")) hunk.lines.push({ kind: "add", old: null, new: now++, text })
    else if (line.startsWith("-")) hunk.lines.push({ kind: "remove", old: old++, new: null, text })
    else hunk.lines.push({ kind: "context", old: old++, new: now++, text })
  }
  return parsed
}

export const unchangedBefore = (all: readonly Hunk[], index: number) => {
  const hunk = all[index]
  if (!hunk) return 0
  const previous = all[index - 1]
  const end = previous ? previous.oldStart + previous.oldLines : 1
  return Math.max(hunk.oldStart - end, 0)
}

export const pairs = (lines: readonly DiffLine[]): Pair[] => {
  const paired: Pair[] = []
  let removed: DiffLine[] = []
  let added: DiffLine[] = []
  const flush = () => {
    for (let index = 0; index < Math.max(removed.length, added.length); index++) {
      paired.push({ left: removed[index] ?? null, right: added[index] ?? null })
    }
    removed = []
    added = []
  }
  for (const line of lines) {
    if (line.kind === "remove") {
      if (added.length > 0) flush()
      removed.push(line)
    } else if (line.kind === "add") {
      added.push(line)
    } else {
      flush()
      paired.push({ left: line, right: line })
    }
  }
  flush()
  return paired
}

export const shownPath = (path: string, cwd: string) => (path.startsWith(`${cwd}/`) ? path.slice(cwd.length + 1) : path)
