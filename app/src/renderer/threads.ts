import type { Listing, Thread } from "../generated/mozaic_threads.ts"

export type Anchored = { readonly thread: Thread; readonly from: number; readonly to: number }

export type Placement = { readonly placed: readonly Anchored[]; readonly lost: readonly Thread[] }

const STREAM = "thread:"

export const panelSubject = (kind: string, key: string) => `${kind}|${key}`

export const entrySubject = (about: string, panel: string, entry: string) => `${about}|${panel}|${entry}`

export const subjectOf = (
  selection: { readonly panel: string; readonly about: string | null; readonly key: string | null },
  shown: string | undefined,
) => (selection.key?.startsWith(`${selection.about}|${selection.panel}|`) ? selection.key : (shown ?? selection.key))

export const subjectStream = (subject: string) => `${STREAM}${subject}`

export const subjectOfStream = (stream: string) => (stream.startsWith(STREAM) ? stream.slice(STREAM.length) : null)

const escaped = (word: string) => word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")

const wordsPattern = (quote: string) => new RegExp(quote.trim().split(/\s+/).map(escaped).join("\\s+"), "g")

const occurrences = (text: string, quote: string) =>
  quote.trim() === ""
    ? []
    : [...text.matchAll(wordsPattern(quote))].map(({ index, 0: found }) => ({ from: index, to: index + found.length }))

const lineAt = (text: string, offset: number) => {
  let line = 1
  for (let at = text.indexOf("\n"); at !== -1 && at < offset; at = text.indexOf("\n", at + 1)) line++
  return line
}

const nearest = (text: string, found: readonly { from: number; to: number }[], line: number | null) => {
  const [first] = found
  if (line === null || found.length < 2) return first
  const away = ({ from }: { from: number }) => Math.abs(lineAt(text, from) - line)
  return found.reduce((best, each) => (away(each) < away(best) ? each : best))
}

const preferred = (found: readonly { from: number; to: number }[], after: number) => {
  const later = found.filter(({ from }) => from >= after)
  return later.length > 0 ? later : found
}

export const placeThreads = (text: string, threads: readonly Thread[], resolved = false, after = 0): Placement => {
  const shown = threads.filter((thread) => resolved || !thread.resolved)
  const found = shown.map((thread) => ({
    thread,
    at: nearest(text, preferred(occurrences(text, thread.quote), after), thread.line),
  }))
  return {
    placed: found.flatMap(({ thread, at }) => (at === undefined ? [] : [{ thread, from: at.from, to: at.to }])),
    lost: found.flatMap(({ thread, at }) => (at === undefined && !thread.resolved ? [thread] : [])),
  }
}

export const groupedByWords = (placed: readonly Anchored[]) => {
  const groups = new Map<string, Anchored[]>()
  for (const each of placed) {
    const key = `${each.from}:${each.to}`
    groups.set(key, [...(groups.get(key) ?? []), each])
  }
  return [...groups].map(([key, found]) => ({ key, found }))
}

export type Chip = "answering" | "answered"

export const chipOf = (threads: readonly Thread[]): Chip | null => {
  const open = threads.filter((thread) => !thread.resolved)
  if (open.some((thread) => thread.answering)) return "answering"
  return open.some((thread) => thread.unread) ? "answered" : null
}

export const countOf = (threads: readonly Thread[]) =>
  threads.filter((thread) => !thread.resolved).reduce((total, thread) => total + thread.comments.length, 0)

const BLOCKS = new Set([
  "ADDRESS",
  "ARTICLE",
  "ASIDE",
  "BLOCKQUOTE",
  "DD",
  "DIV",
  "DL",
  "DT",
  "FIGURE",
  "H1",
  "H2",
  "H3",
  "H4",
  "H5",
  "H6",
  "HR",
  "LI",
  "OL",
  "P",
  "PRE",
  "SECTION",
  "TABLE",
  "TD",
  "TH",
  "TR",
  "UL",
])

const SKIPPED = "script, style, textarea, input, [data-threads-skip]"

export const blockOf = (node: Node) => {
  for (let up = node.parentElement; up !== null; up = up.parentElement) if (BLOCKS.has(up.tagName)) return up
  return null
}

export type TextMap = {
  readonly text: string
  readonly range: (from: number, to: number) => Range | null
  readonly startOf: (within: Element) => number | undefined
}

export const textMap = (root: Element): TextMap => {
  const pieces: { node: Text; start: number }[] = []
  let text = ""
  let previous: Node | null = null
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
    acceptNode: (node) => (node.parentElement?.closest(SKIPPED) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT),
  })
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    if (previous !== null && blockOf(previous) !== blockOf(node)) text += "\n"
    pieces.push({ node: node as Text, start: text.length })
    text += node.textContent ?? ""
    previous = node
  }
  const within = (offset: number, ending: boolean) =>
    pieces.find(
      ({ node, start }) =>
        (ending ? offset > start : offset >= start) && offset <= start + (node.textContent?.length ?? 0),
    )
  return {
    text,
    startOf: (within) => pieces.find(({ node }) => within.contains(node))?.start,
    range: (from, to) => {
      const first = within(from, false)
      const last = within(to, true)
      if (first === undefined || last === undefined) return null
      const range = document.createRange()
      range.setStart(first.node, from - first.start)
      range.setEnd(last.node, to - last.start)
      return range
    },
  }
}

export const threadSpots = (text: string, threads: readonly Thread[], resolved: boolean, open: readonly string[]) =>
  groupedByWords(placeThreads(text, threads, resolved).placed).map(({ found }) => {
    const [first] = found
    const own = found.map(({ thread }) => thread)
    return {
      threads: own.map(({ id }) => id),
      from: first?.from ?? 0,
      to: first?.to ?? 0,
      count: own.reduce((total, thread) => total + thread.comments.length, 0),
      open: own.some(({ id }) => open.includes(id)),
    }
  })

export type Corner = { readonly left: number; readonly top: number }

export type HostBox = {
  readonly rect: { readonly left: number; readonly top: number; readonly width: number }
  readonly layoutWidth: number
  readonly border: Corner
}

export const scaleOf = ({ rect, layoutWidth }: HostBox) =>
  layoutWidth > 0 && rect.width > 0 ? rect.width / layoutWidth : 1

export const inHost = (at: Corner, host: HostBox, below = 0): Corner => {
  const scale = scaleOf(host)
  return {
    left: (at.left - host.rect.left) / scale - host.border.left,
    top: (at.top - host.rect.top) / scale - host.border.top - below,
  }
}

export const SLOT = "thread-slot"

export const slotAfter = (block: Element | null, root: Element): HTMLElement => {
  const beside = block !== null && block !== root && root.contains(block)
  const found = beside ? block.nextElementSibling : root.lastElementChild
  if (found instanceof HTMLElement && found.classList.contains(SLOT)) return found
  const slot = document.createElement("div")
  slot.className = SLOT
  slot.setAttribute("data-threads-skip", "")
  if (beside) block.after(slot)
  else root.append(slot)
  return slot
}

export const dropSlots = (root: Element, keep: ReadonlySet<Element>) => {
  for (const slot of root.querySelectorAll(`.${SLOT}`)) if (!keep.has(slot)) slot.remove()
}

export const panelOfSubject = (subject: string) => {
  const [, panel, entry, ...rest] = subject.split("|")
  return panel !== undefined && entry !== undefined && rest.length === 0 ? panel : null
}

export type Found = {
  readonly subject: string
  readonly panel: string
  readonly thread: Thread
  readonly place: string | null
  readonly order: number
}

export const threadsOnPanels = (
  panels: readonly string[],
  own: ReadonlyMap<string, string>,
  listings: readonly Listing[],
  threadsOf: (subject: string) => readonly Thread[],
): readonly Found[] => {
  const seen = new Set<string>()
  return panels
    .flatMap((panel) => {
      const subjects = [
        own.get(panel),
        ...listings.filter(({ subject }) => panelOfSubject(subject) === panel).map(({ subject }) => subject),
      ]
      return [...new Set(subjects)].flatMap((subject) =>
        subject === undefined
          ? []
          : threadsOf(subject).map((thread): Found => {
              const at = listings.findIndex((each) => each.thread === thread.id)
              return {
                subject,
                panel,
                thread,
                place: at === -1 ? null : (listings[at]?.place ?? null) || null,
                order: at,
              }
            }),
      )
    })
    .filter(({ thread }) => !seen.has(thread.id) && seen.add(thread.id))
    .sort((one, other) => other.order - one.order)
}

export const openCount = (found: readonly Found[]) => found.filter(({ thread }) => !thread.resolved).length

export const shortPlace = (place: string) => {
  if (/^[a-z]+:\/\//i.test(place)) return place.replace(/^[a-z]+:\/\/(www\.)?/i, "")
  return place.slice(place.lastIndexOf("/") + 1)
}

export const whereIs = (title: string, place: string | null) => {
  if (place === null) return title
  const short = shortPlace(place)
  return short.startsWith(title) ? short : `${title} · ${short}`
}
