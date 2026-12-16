export type Stop = { readonly key: string; readonly line: number | null }

export type Trail = { readonly back: readonly Stop[]; readonly forward: readonly Stop[] }

export const NO_TRAIL: Trail = { back: [], forward: [] }

export const MOST_STOPS = 50

export const replaced = ({ back }: Trail, from: Stop): Trail => ({
  back: [...back, from].slice(-MOST_STOPS),
  forward: [],
})

export type Travel = { readonly to: Stop; readonly trail: Trail }

export const goneBack = ({ back, forward }: Trail, now: Stop): Travel | null => {
  const to = back.at(-1)
  return to === undefined ? null : { to, trail: { back: back.slice(0, -1), forward: [now, ...forward] } }
}

export const goneForward = ({ back, forward }: Trail, now: Stop): Travel | null => {
  const [to, ...rest] = forward
  return to === undefined ? null : { to, trail: { back: [...back, now], forward: rest } }
}

export const travelKey = (event: {
  readonly metaKey: boolean
  readonly shiftKey: boolean
  readonly altKey: boolean
  readonly ctrlKey: boolean
  readonly key: string
}) =>
  event.metaKey && !event.shiftKey && !event.altKey && !event.ctrlKey
    ? event.key === "["
      ? "back"
      : event.key === "]"
        ? "forward"
        : null
    : null
