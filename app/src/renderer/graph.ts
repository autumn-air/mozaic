import type { NodeShape } from "../generated/mozaic_ui.ts"

export const NODE = { w: 136, h: 40 }
export const EDGE_LABEL = { maxLetters: 26, h: 18 }
const PASS_W = 12
const GAP = { x: 24, y: 64 }
const LABELLED_GAP_Y = 84
export const APART = 16
const SWEEPS = 4
const LETTER_W = 6.5
const CHIP_PAD = 16
const CHIP_LETTER_W = 6
const SAMPLE_STEPS = 40
const NEAR = 2
const NODE_CLEARANCE = 4
const SHARES = [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74, 0.2, 0.8]

export type Arrow = { readonly from: string; readonly to: string; readonly label?: string | null | undefined }

export type Point = { readonly x: number; readonly y: number }

export type Rect = Point & { readonly w: number; readonly h: number }

export type Laid = {
  readonly at: ReadonlyMap<string, Point>
  readonly paths: ReadonlyMap<string, string>
  readonly samples: ReadonlyMap<string, readonly Point[]>
  readonly labels: ReadonlyMap<string, Rect>
  readonly width: number
  readonly height: number
}

type Sized = {
  readonly label: string
  readonly detail?: string | null | undefined
  readonly shape?: NodeShape | null | undefined
}

const SIDE_ROOM: Readonly<Record<NodeShape, number>> = {
  rectangle: 18,
  roundEdges: 26,
  stadium: 50,
  subroutine: 38,
  cylinder: 18,
  circle: 42,
  asymmetric: 38,
  rhombus: 86,
  hexagon: 50,
  parallelogram: 46,
  parallelogramAlt: 46,
  trapezoid: 48,
  trapezoidAlt: 48,
  doubleCircle: 50,
}

export const SHAPES = Object.keys(SIDE_ROOM) as readonly NodeShape[]

const ROUND: ReadonlySet<NodeShape> = new Set(["circle", "doubleCircle"])
const ROUND_MIN_W = 64

export const sideRoom = (shape: NodeShape | null | undefined) => SIDE_ROOM[shape ?? "rectangle"]

export const shownEdgeLabel = (label: string) =>
  label.length > EDGE_LABEL.maxLetters ? `${label.slice(0, EDGE_LABEL.maxLetters)}…` : label

export type Measure = (text: string) => number

export const estimated: Measure = (text) => text.length * LETTER_W

export const nodeWidth = ({ label, detail, shape }: Sized, measure: Measure = estimated) => {
  const text = Math.max(measure(label), detail ? measure(detail) : 0)
  const wanted = Math.ceil(text) + sideRoom(shape)
  const least = shape != null && ROUND.has(shape) ? ROUND_MIN_W : NODE.w
  return Math.min(2 * NODE.w, Math.max(least, wanted))
}

const chipWidth = (label: string) => shownEdgeLabel(label).length * CHIP_LETTER_W + CHIP_PAD

export const arrowKey = ({ from, to }: Arrow) => `${from}->${to}`

const passKey = (arrow: Arrow, layer: number) => `${arrowKey(arrow)}#${layer}`

export const ranks = (ids: readonly string[], arrows: readonly Arrow[]): ReadonlyMap<string, number> => {
  const out = new Map(ids.map((id) => [id, [] as string[]]))
  for (const { from, to } of arrows) if (from !== to && out.has(to)) out.get(from)?.push(to)
  const rank = new Map<string, number>()
  const visiting = new Set<string>()
  const visit = (id: string): number => {
    const known = rank.get(id)
    if (known !== undefined) return known
    if (visiting.has(id)) return 0
    visiting.add(id)
    const below = (out.get(id) ?? []).map(visit)
    visiting.delete(id)
    const mine = below.length === 0 ? 0 : 1 + Math.max(...below)
    rank.set(id, mine)
    return mine
  }
  for (const id of ids) visit(id)
  return rank
}

const centered = (layers: readonly (readonly string[])[]) =>
  new Map(layers.flatMap((layer) => layer.map((id, at) => [id, at - (layer.length - 1) / 2] as const)))

const mean = (values: readonly number[]) => values.reduce((sum, value) => sum + value, 0) / values.length

const known = (arrow: Arrow, layerOf: ReadonlyMap<string, number>) =>
  arrow.from !== arrow.to && layerOf.has(arrow.from) && layerOf.has(arrow.to)

type Split = (layer: readonly string[]) => readonly (readonly string[])[]

const whole: Split = (layer) => [layer]

export const layered = (
  ids: readonly string[],
  arrows: readonly Arrow[],
  split: Split = whole,
): readonly (readonly string[])[] => {
  const rank = ranks(ids, arrows)
  const top = Math.max(0, ...rank.values())
  const ranked: string[][] = Array.from({ length: top + 1 }, () => [])
  for (const id of ids) ranked[top - (rank.get(id) ?? 0)]?.push(id)
  const layers = ranked.flatMap((layer) => split(layer).map((row) => [...row]))
  const layerOf = new Map(layers.flatMap((layer, at) => layer.map((id) => [id, at] as const)))
  const neighbors = new Map<string, string[]>()
  const link = (a: string, b: string) => {
    neighbors.set(a, [...(neighbors.get(a) ?? []), b])
    neighbors.set(b, [...(neighbors.get(b) ?? []), a])
  }
  for (const arrow of arrows) {
    if (!known(arrow, layerOf)) continue
    const start = layerOf.get(arrow.from) ?? 0
    const end = layerOf.get(arrow.to) ?? 0
    let last = arrow.from
    for (let layer = start + 1; layer < end; layer++) {
      const pass = passKey(arrow, layer)
      layers[layer]?.push(pass)
      layerOf.set(pass, layer)
      link(last, pass)
      last = pass
    }
    link(last, arrow.to)
  }
  for (let sweep = 0; sweep < SWEEPS; sweep++) {
    const down = sweep % 2 === 0
    const order = layers.map((_, at) => at)
    if (!down) order.reverse()
    for (const at of order.slice(1)) {
      const position = centered(layers)
      const settled = (id: string) => {
        const layer = layerOf.get(id) ?? at
        return down ? layer < at : layer > at
      }
      const pull = (id: string) => {
        const near = (neighbors.get(id) ?? []).filter(settled)
        return near.length === 0 ? (position.get(id) ?? 0) : mean(near.map((each) => position.get(each) ?? 0))
      }
      layers[at]?.sort((a, b) => pull(a) - pull(b))
    }
  }
  return layers
}

export type Route = { readonly d: string; readonly samples: readonly Point[] }

const cubic = (from: Point, first: Point, second: Point, to: Point, at: number): Point => {
  const rest = 1 - at
  const mixed = (a: number, b: number, c: number, d: number) =>
    rest ** 3 * a + 3 * rest ** 2 * at * b + 3 * rest * at ** 2 * c + at ** 3 * d
  return { x: mixed(from.x, first.x, second.x, to.x), y: mixed(from.y, first.y, second.y, to.y) }
}

const along = (from: Point, to: Point, at: number): Point => {
  const bend = (to.y - from.y) / 2
  return cubic(from, { x: from.x, y: from.y + bend }, { x: to.x, y: to.y - bend }, to, at)
}

export const sideRoute = (from: Point, to: Point): Route => {
  const bend = (to.x - from.x) / 2
  const first = { x: from.x + bend, y: from.y }
  const second = { x: to.x - bend, y: to.y }
  const samples = [from]
  for (let step = 1; step <= SAMPLE_STEPS; step++) samples.push(cubic(from, first, second, to, step / SAMPLE_STEPS))
  return {
    d: `M ${from.x} ${from.y} C ${first.x} ${first.y} ${second.x} ${second.y} ${to.x} ${to.y}`,
    samples,
  }
}

export const route = (points: readonly Point[]): Route => {
  const [first, ...rest] = points
  if (!first) return { d: "", samples: [] }
  let d = `M ${first.x} ${first.y}`
  let from = first
  const samples: Point[] = [first]
  rest.forEach((to, at) => {
    if (at % 2 === 1) {
      d += ` L ${to.x} ${to.y}`
      for (let step = 1; step <= SAMPLE_STEPS; step++) {
        const share = step / SAMPLE_STEPS
        samples.push({ x: from.x + (to.x - from.x) * share, y: from.y + (to.y - from.y) * share })
      }
    } else {
      const bend = (to.y - from.y) / 2
      d += ` C ${from.x} ${from.y + bend} ${to.x} ${to.y - bend} ${to.x} ${to.y}`
      for (let step = 1; step <= SAMPLE_STEPS; step++) samples.push(along(from, to, step / SAMPLE_STEPS))
    }
    from = to
  })
  return { d, samples }
}

const overlaps = (a: Rect, b: Rect) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h

const covers = (rect: Rect, point: Point) =>
  point.x > rect.x - NEAR &&
  point.x < rect.x + rect.w + NEAR &&
  point.y > rect.y - NEAR &&
  point.y < rect.y + rect.h + NEAR

export const placedLabels = (
  chips: readonly { readonly key: string; readonly w: number; readonly h: number }[],
  routes: ReadonlyMap<string, readonly Point[]>,
  nodes: readonly Rect[],
): ReadonlyMap<string, Rect> => {
  const taken: Rect[] = nodes.map((node) => ({
    x: node.x - NODE_CLEARANCE,
    y: node.y - NODE_CLEARANCE,
    w: node.w + 2 * NODE_CLEARANCE,
    h: node.h + 2 * NODE_CLEARANCE,
  }))
  const placed = new Map<string, Rect>()
  for (const { key, w, h } of chips) {
    const mine = routes.get(key) ?? []
    const others = [...routes].filter(([other]) => other !== key).map(([, points]) => points)
    const at = (share: number) => mine[Math.min(mine.length - 1, Math.round(share * (mine.length - 1)))]
    const box = (share: number, shift: number): Rect | null => {
      const point = at(share)
      return point ? { x: point.x - w / 2 + shift, y: point.y - h / 2, w, h } : null
    }
    const tried = [0, w / 2 + NODE_CLEARANCE, -(w / 2 + NODE_CLEARANCE)]
      .flatMap((shift) => SHARES.map((share) => box(share, shift)))
      .filter((rect): rect is Rect => rect !== null)
    const clearOfNodes = (rect: Rect) => !taken.some((other) => overlaps(rect, other))
    const clearOfLines = (rect: Rect) => !others.some((points) => points.some((point) => covers(rect, point)))
    const chosen =
      tried.find((rect) => clearOfNodes(rect) && clearOfLines(rect)) ?? tried.find(clearOfNodes) ?? box(0.5, 0)
    if (!chosen) continue
    taken.push(chosen)
    placed.set(key, chosen)
  }
  return placed
}

export const opposite = (arrow: Arrow, keys: ReadonlySet<string>) =>
  keys.has(arrowKey({ from: arrow.to, to: arrow.from }))

export const labelsFor = (
  arrows: readonly Arrow[],
  samples: ReadonlyMap<string, readonly Point[]>,
  nodes: readonly Rect[],
): ReadonlyMap<string, Rect> => {
  const chips = arrows
    .filter((arrow) => arrow.label && samples.has(arrowKey(arrow)))
    .map((arrow) => ({ key: arrowKey(arrow), w: chipWidth(arrow.label ?? ""), h: EDGE_LABEL.h }))
  return placedLabels(chips, samples, nodes)
}

const gapsHolding = (layers: readonly (readonly string[])[], arrows: readonly Arrow[]): ReadonlySet<number> => {
  const layerOf = new Map(layers.flatMap((layer, at) => layer.map((id) => [id, at] as const)))
  const holding = new Set<number>()
  for (const arrow of arrows) {
    if (!arrow.label) continue
    const start = layerOf.get(arrow.from)
    const end = layerOf.get(arrow.to)
    if (start === undefined || end === undefined) continue
    for (let gap = Math.min(start, end); gap < Math.max(start, end); gap++) holding.add(gap)
  }
  return holding
}

const WRAPS_BELOW = 600

export const wrappedTo = (room: number | null) =>
  room !== null && room > 0 && room < WRAPS_BELOW ? room : Number.POSITIVE_INFINITY

const wrapped = (layer: readonly string[], room: number, widthOf: (id: string) => number) => {
  const rows: string[][] = []
  let span = 0
  for (const id of layer) {
    const row = rows.at(-1)
    const wider = span + GAP.x + widthOf(id)
    if (row !== undefined && wider <= room) {
      row.push(id)
      span = wider
    } else {
      rows.push([id])
      span = widthOf(id)
    }
  }
  return rows
}

export const laidOut = (
  ids: readonly string[],
  arrows: readonly Arrow[],
  widths: ReadonlyMap<string, number> = new Map(),
  room = Number.POSITIVE_INFINITY,
): Laid => {
  const real = new Set(ids)
  const widthOf = (id: string) => (real.has(id) ? (widths.get(id) ?? NODE.w) : PASS_W)
  const layers = layered(ids, arrows, (layer) => wrapped(layer, room, widthOf))
  const spanOf = (layer: readonly string[]) =>
    layer.reduce((sum, id) => sum + widthOf(id), 0) + Math.max(0, layer.length - 1) * GAP.x
  const width = Math.max(NODE.w, ...layers.map(spanOf))
  const labelled = gapsHolding(layers, arrows)
  const tops: number[] = []
  layers.forEach((_, row) => {
    const above = tops[row - 1]
    tops.push(above === undefined ? 0 : above + NODE.h + (labelled.has(row - 1) ? LABELLED_GAP_Y : GAP.y))
  })
  const corner = new Map<string, Point>()
  layers.forEach((layer, row) => {
    let x = (width - spanOf(layer)) / 2
    for (const id of layer) {
      corner.set(id, { x, y: tops[row] ?? 0 })
      x += widthOf(id) + GAP.x
    }
  })
  const middle = (id: string) => (corner.get(id)?.x ?? 0) + widthOf(id) / 2
  const keys = new Set(arrows.map(arrowKey))
  const routes = new Map<string, Route>()
  for (const arrow of arrows) {
    const from = corner.get(arrow.from)
    const to = corner.get(arrow.to)
    if (!from || !to || arrow.from === arrow.to) continue
    const key = arrowKey(arrow)
    const down = to.y > from.y
    const shift = opposite(arrow, keys) ? (down ? -APART : APART) : 0
    if (!down) {
      routes.set(
        key,
        route([
          { x: middle(arrow.from) + shift, y: from.y },
          { x: middle(arrow.to) + shift, y: to.y + NODE.h },
        ]),
      )
      continue
    }
    const passes = layers.flatMap((layer) => layer.filter((id) => id.startsWith(`${key}#`)))
    const through = passes.flatMap((pass) => {
      const at = corner.get(pass)
      return at
        ? [
            { x: middle(pass), y: at.y },
            { x: middle(pass), y: at.y + NODE.h },
          ]
        : []
    })
    routes.set(
      key,
      route([
        { x: middle(arrow.from) + shift, y: from.y + NODE.h },
        ...through,
        { x: middle(arrow.to) + shift, y: to.y },
      ]),
    )
  }
  const at = new Map([...corner].filter(([id]) => real.has(id)))
  const nodes = [...at].map(([id, point]) => ({ ...point, w: widthOf(id), h: NODE.h }))
  const samples = new Map([...routes].map(([key, found]) => [key, found.samples]))
  const labels = labelsFor(arrows, samples, nodes)
  const paths = new Map([...routes].map(([key, found]) => [key, found.d]))
  const last = tops[tops.length - 1] ?? 0
  return { at, paths, samples, labels, width, height: last + NODE.h }
}
