export type Match = { readonly from: number; readonly to: number }

export type Found = { readonly count: number; readonly at: number | null }

export type Findable = {
  readonly find: (query: string, matchCase: boolean) => number | null
  readonly show: (at: number) => void
  readonly step?: (by: 1 | -1) => void
  readonly reports?: (listener: (found: Found) => void) => void
  readonly clear: () => void
  readonly selected: () => string | Promise<string>
  readonly focus: () => void
}

export const matchesIn = (text: string, query: string, matchCase: boolean): readonly Match[] => {
  if (query === "") return []
  const haystack = matchCase ? text : text.toLowerCase()
  const needle = matchCase ? query : query.toLowerCase()
  const found: Match[] = []
  for (let at = haystack.indexOf(needle); at >= 0; at = haystack.indexOf(needle, at + needle.length)) {
    found.push({ from: at, to: at + needle.length })
  }
  return found
}

export const stepped = (at: number | null, count: number, by: 1 | -1): number | null => {
  if (count === 0) return null
  if (at === null) return by > 0 ? 0 : count - 1
  return (at + by + count) % count
}

export const located = (starts: readonly number[], offset: number) => {
  let low = 0
  let high = starts.length - 1
  while (low < high) {
    const middle = Math.ceil((low + high) / 2)
    if ((starts[middle] ?? 0) <= offset) low = middle
    else high = middle - 1
  }
  return low
}

export const findQuery = (selected: string) => (selected.includes("\n") ? "" : selected)

const shown = new Map<object, { readonly all: readonly Range[]; readonly current: Range | null }>()

const paint = () => {
  const all = [...shown.values()]
  CSS.highlights.set("find", new Highlight(...all.flatMap((each) => each.all)))
  CSS.highlights.set("find-current", new Highlight(...all.flatMap((each) => (each.current ? [each.current] : []))))
}

const textRanges = (root: HTMLElement, query: string, matchCase: boolean): Range[] => {
  const nodes: Text[] = []
  const starts: number[] = []
  let text = ""
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!(node instanceof Text)) continue
    nodes.push(node)
    starts.push(text.length)
    text += node.data
  }
  return matchesIn(text, query, matchCase).flatMap(({ from, to }) => {
    const first = located(starts, from)
    const last = located(starts, to - 1)
    const start = nodes[first]
    const end = nodes[last]
    if (!start || !end) return []
    const range = document.createRange()
    range.setStart(start, from - (starts[first] ?? 0))
    range.setEnd(end, to - (starts[last] ?? 0))
    return [range]
  })
}

export const textFinder = (root: HTMLElement, focus = () => root.focus()): Findable => {
  const owner = {}
  let ranges: readonly Range[] = []
  return {
    find: (query, matchCase) => {
      ranges = textRanges(root, query, matchCase)
      shown.set(owner, { all: ranges, current: null })
      paint()
      return ranges.length
    },
    show: (at) => {
      const range = ranges[at] ?? null
      shown.set(owner, { all: ranges, current: range })
      paint()
      range?.startContainer.parentElement?.scrollIntoView({ block: "center" })
    },
    clear: () => {
      ranges = []
      shown.delete(owner)
      paint()
    },
    selected: () => {
      const selection = getSelection()
      return selection?.anchorNode && root.contains(selection.anchorNode) ? selection.toString() : ""
    },
    focus,
  }
}
