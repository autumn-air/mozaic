export type Ticked = { readonly keys: ReadonlySet<string>; readonly anchor: string | null }

export const NOTHING_TICKED: Ticked = { keys: new Set(), anchor: null }

export type AllState = "none" | "some" | "all"

const between = (order: readonly string[], from: string, to: string): readonly string[] => {
  const [first, last] = [order.indexOf(from), order.indexOf(to)].sort((a, b) => a - b)
  return order.slice(first, (last ?? 0) + 1)
}

export const toggledRow = (ticked: Ticked, order: readonly string[], key: string, range: boolean): Ticked => {
  const on = !ticked.keys.has(key)
  const anchored = range && ticked.anchor !== null && order.includes(ticked.anchor)
  const changed = anchored && ticked.anchor !== null ? between(order, ticked.anchor, key) : [key]
  const keys = new Set(ticked.keys)
  for (const each of changed) {
    if (on) keys.add(each)
    else keys.delete(each)
  }
  return { keys, anchor: key }
}

export const tickedInOrder = ({ keys }: Ticked, order: readonly string[]): readonly string[] =>
  order.filter((key) => keys.has(key))

export const allState = (ticked: Ticked, order: readonly string[]): AllState => {
  const count = tickedInOrder(ticked, order).length
  if (count === 0) return "none"
  return count === order.length ? "all" : "some"
}

export const allToggled = (ticked: Ticked, order: readonly string[]): Ticked =>
  allState(ticked, order) === "all" ? NOTHING_TICKED : { keys: new Set(order), anchor: null }
