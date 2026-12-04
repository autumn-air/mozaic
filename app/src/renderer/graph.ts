export const NODE = { w: 136, h: 40 }
const PASS_W = 12
const GAP = { x: 24, y: 64 }
const SWEEPS = 4

type Arrow = { readonly from: string; readonly to: string }

export type Point = { readonly x: number; readonly y: number }

export type Laid = {
  readonly at: ReadonlyMap<string, Point>
  readonly paths: ReadonlyMap<string, string>
  readonly width: number
  readonly height: number
}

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

export const layered = (ids: readonly string[], arrows: readonly Arrow[]): readonly (readonly string[])[] => {
  const rank = ranks(ids, arrows)
  const top = Math.max(0, ...rank.values())
  const layers: string[][] = Array.from({ length: top + 1 }, () => [])
  for (const id of ids) layers[top - (rank.get(id) ?? 0)]?.push(id)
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

const widthOf = (id: string, real: ReadonlySet<string>) => (real.has(id) ? NODE.w : PASS_W)

const route = (points: readonly Point[]) => {
  const [first, ...rest] = points
  if (!first) return ""
  let path = `M ${first.x} ${first.y}`
  let from = first
  rest.forEach((to, at) => {
    if (at % 2 === 1) path += ` L ${to.x} ${to.y}`
    else {
      const bend = (to.y - from.y) / 2
      path += ` C ${from.x} ${from.y + bend} ${to.x} ${to.y - bend} ${to.x} ${to.y}`
    }
    from = to
  })
  return path
}

export const laidOut = (ids: readonly string[], arrows: readonly Arrow[]): Laid => {
  const layers = layered(ids, arrows)
  const real = new Set(ids)
  const spanOf = (layer: readonly string[]) =>
    layer.reduce((sum, id) => sum + widthOf(id, real), 0) + Math.max(0, layer.length - 1) * GAP.x
  const width = Math.max(NODE.w, ...layers.map(spanOf))
  const corner = new Map<string, Point>()
  layers.forEach((layer, row) => {
    let x = (width - spanOf(layer)) / 2
    for (const id of layer) {
      corner.set(id, { x, y: row * (NODE.h + GAP.y) })
      x += widthOf(id, real) + GAP.x
    }
  })
  const middle = (id: string) => (corner.get(id)?.x ?? 0) + widthOf(id, real) / 2
  const paths = new Map<string, string>()
  for (const arrow of arrows) {
    const from = corner.get(arrow.from)
    const to = corner.get(arrow.to)
    if (!from || !to || arrow.from === arrow.to) continue
    if (to.y <= from.y) {
      paths.set(
        arrowKey(arrow),
        route([
          { x: middle(arrow.from), y: from.y },
          { x: middle(arrow.to), y: to.y + NODE.h },
        ]),
      )
      continue
    }
    const passes = layers.flatMap((layer) => layer.filter((id) => id.startsWith(`${arrowKey(arrow)}#`)))
    const through = passes.flatMap((pass) => {
      const at = corner.get(pass)
      return at
        ? [
            { x: middle(pass), y: at.y },
            { x: middle(pass), y: at.y + NODE.h },
          ]
        : []
    })
    paths.set(
      arrowKey(arrow),
      route([{ x: middle(arrow.from), y: from.y + NODE.h }, ...through, { x: middle(arrow.to), y: to.y }]),
    )
  }
  const at = new Map([...corner].filter(([id]) => real.has(id)))
  return { at, paths, width, height: layers.length * NODE.h + (layers.length - 1) * GAP.y }
}
