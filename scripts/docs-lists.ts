import { readFileSync, writeFileSync } from "node:fs"
import path from "node:path"
import { fileURLToPath } from "node:url"

export type ListSpec = {
  readonly name: string
  readonly file: string
  readonly heading: RegExp
  readonly entry: RegExp
  readonly orderedFrom: number
}

const DECISIONS = "docs/decisions/0026-release-1-open-extensions.md"
const TABLE = "docs/decisions/README.md"
const NOTES = "docs/release-1.md"
const COMPLETE_FROM = 274
const SHOWN = 6

export const lists: readonly ListSpec[] = [
  { name: "decisions", file: DECISIONS, heading: /^## Decision$/, entry: /^- \*\*D\d+/, orderedFrom: 0 },
  { name: "feedback log", file: DECISIONS, heading: /^## Feedback log$/, entry: /^- /, orderedFrom: 0 },
  { name: "decision table", file: TABLE, heading: /^## Decision log$/, entry: /^\| D\d+ \|/, orderedFrom: 0 },
  { name: "release notes", file: NOTES, heading: /^## Progress$/, entry: /^- /, orderedFrom: 214 },
]

type Entry = { readonly lines: readonly string[]; readonly at: number; readonly own: number | null }
type Segment = { readonly entry: Entry } | { readonly other: readonly string[] }

const firstD = (line: string): number | null => {
  const found = /D(\d+)/.exec(line)
  return found?.[1] ? Number(found[1]) : null
}

const region = (lines: readonly string[], heading: RegExp) => {
  const from = lines.findIndex((line) => heading.test(line))
  if (from < 0) return null
  const next = lines.findIndex((line, at) => at > from && /^## /.test(line))
  return { from: from + 1, to: next < 0 ? lines.length : next }
}

const segments = (lines: readonly string[], from: number, to: number, entry: RegExp): readonly Segment[] => {
  const found: Segment[] = []
  let others: string[] = []
  let open: { lines: string[]; at: number } | null = null
  const close = () => {
    if (open) found.push({ entry: { lines: open.lines, at: open.at, own: firstD(open.lines[0] ?? "") } })
    open = null
  }
  const flush = () => {
    if (others.length > 0) found.push({ other: others })
    others = []
  }
  for (let at = from; at < to; at++) {
    const line = lines[at] ?? ""
    if (entry.test(line)) {
      close()
      flush()
      open = { lines: [line], at: at + 1 }
    } else if (open && /^\s+\S/.test(line)) {
      open.lines.push(line)
    } else {
      close()
      others.push(line)
    }
  }
  close()
  flush()
  return found
}

const entriesOf = (all: readonly Segment[]): readonly Entry[] =>
  all.flatMap((each) => ("entry" in each ? [each.entry] : []))

const effective = (entries: readonly Entry[]): readonly number[] => {
  let carried = 0
  return entries.map((each) => {
    carried = each.own ?? carried
    return carried
  })
}

const ordered = (spec: ListSpec, entries: readonly Entry[]) => {
  const keys = effective(entries)
  const cut = keys.findIndex((key) => key >= spec.orderedFrom)
  return { keys, cut: cut < 0 ? entries.length : cut }
}

const parse = (text: string, spec: ListSpec) => {
  const lines = text.split("\n")
  const bounds = region(lines, spec.heading)
  if (!bounds) return null
  return { lines, ...bounds, all: segments(lines, bounds.from, bounds.to, spec.entry) }
}

const preview = (entry: Entry) => entry.lines[0]?.slice(0, 60) ?? ""

export const listProblems = (text: string, spec: ListSpec): readonly string[] => {
  const parsed = parse(text, spec)
  if (!parsed) return [`${spec.file}: no "${spec.heading.source}" section for the ${spec.name}`]
  const entries = entriesOf(parsed.all)
  const { keys, cut } = ordered(spec, entries)
  const problems: string[] = []
  const seen = new Map<number, Entry>()
  entries.forEach((each, index) => {
    if (index < cut) return
    const key = keys[index] ?? 0
    const before = keys[index - 1]
    if (index > cut && before !== undefined && key < before) {
      problems.push(`${spec.file}:${each.at}: the ${spec.name} has D${key} after D${before}: ${preview(each)}`)
    }
    if (each.own === null) return
    const twin = seen.get(each.own)
    if (twin) {
      problems.push(
        `${spec.file}:${each.at}: the ${spec.name} has D${each.own} twice, here and on line ${twin.at}; a merge kept two versions of an edited line, so keep one by hand`,
      )
    }
    seen.set(each.own, each)
  })
  return problems.length > SHOWN
    ? [...problems.slice(0, SHOWN), `${spec.file}: and ${problems.length - SHOWN} more in the ${spec.name}`]
    : problems
}

export const sortedList = (text: string, spec: ListSpec): string => {
  const parsed = parse(text, spec)
  if (!parsed) return text
  const entries = entriesOf(parsed.all)
  const { keys, cut } = ordered(spec, entries)
  const sorted = entries
    .map((each, index) => ({ each, key: keys[index] ?? 0, index }))
    .slice(cut)
    .sort((a, b) => a.key - b.key || a.index - b.index)
    .map(({ each }) => each)
  const queue = [...entries.slice(0, cut), ...sorted]
  const rebuilt = parsed.all.flatMap((each) => ("entry" in each ? (queue.shift()?.lines ?? []) : each.other))
  return [...parsed.lines.slice(0, parsed.from), ...rebuilt, ...parsed.lines.slice(parsed.to)].join("\n")
}

const own = (text: string, spec: ListSpec): ReadonlySet<number> => {
  const parsed = parse(text, spec)
  const keys = (parsed ? entriesOf(parsed.all) : []).flatMap((each) => (each.own === null ? [] : [each.own]))
  return new Set(keys)
}

export const completenessProblems = (read: (file: string) => string): readonly string[] => {
  const [decisions, feedback, table, notes] = lists.map((spec) => own(read(spec.file), spec))
  if (!decisions || !feedback || !table || !notes) return []
  const gaps = (name: string, kept: ReadonlySet<number>, from: number) =>
    [...decisions]
      .filter((number) => number >= from && !kept.has(number))
      .map((number) => `D${number} has an entry in ${DECISIONS} but nothing in ${name}`)
  return [
    ...gaps("the decision table in docs/decisions/README.md", table, 0),
    ...gaps("the feedback log", feedback, COMPLETE_FROM),
    ...gaps("the release notes in docs/release-1.md", notes, COMPLETE_FROM),
  ]
}

export const allProblems = (read: (file: string) => string): readonly string[] => [
  ...lists.flatMap((spec) => listProblems(read(spec.file), spec)),
  ...completenessProblems(read),
]

const root = fileURLToPath(new URL("..", import.meta.url))
const readFromRoot = (file: string) => readFileSync(path.join(root, file), "utf8")

if (import.meta.main) {
  const fix = process.argv.includes("--fix")
  if (fix) {
    for (const file of new Set(lists.map((spec) => spec.file))) {
      const before = readFromRoot(file)
      const after = lists.filter((spec) => spec.file === file).reduce((text, spec) => sortedList(text, spec), before)
      if (after !== before) {
        writeFileSync(path.join(root, file), after)
        console.log(`sorted ${file}`)
      }
    }
  }
  const problems = allProblems(readFromRoot)
  for (const problem of problems) console.error(problem)
  if (problems.length > 0) {
    console.error(
      fix
        ? "The lists are in order now; what's left needs a hand."
        : "Run `bun scripts/docs-lists.ts --fix` to put the lists in order; a twin or a missing entry needs a hand.",
    )
    process.exit(1)
  }
}
