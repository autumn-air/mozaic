import fs from "node:fs"
import path from "node:path"

export type Bounds = { readonly x: number; readonly y: number; readonly width: number; readonly height: number }

export const DEFAULT_SIZE = { width: 1100, height: 820 }

export const MIN_SIZE = { width: 720, height: 480 }

const FILE = "window-bounds.json"

const isBounds = (value: unknown): value is Bounds =>
  typeof value === "object" &&
  value !== null &&
  ["x", "y", "width", "height"].every((key) => Number.isFinite((value as Record<string, unknown>)[key]))

const overlap = (a: Bounds, b: Bounds) =>
  Math.max(0, Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x)) *
  Math.max(0, Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y))

const within = (value: number, low: number, high: number) => Math.min(Math.max(value, low), Math.max(low, high))

const fitted = (saved: Bounds, area: Bounds): Bounds => {
  const width = within(saved.width, MIN_SIZE.width, area.width)
  const height = within(saved.height, MIN_SIZE.height, area.height)
  return {
    width,
    height,
    x: within(saved.x, area.x, area.x + area.width - width),
    y: within(saved.y, area.y, area.y + area.height - height),
  }
}

export const keepOnScreen = (saved: Bounds | null, areas: readonly Bounds[]): Partial<Bounds> => {
  if (saved === null) return DEFAULT_SIZE
  const best = areas.reduce<Bounds | null>(
    (chosen, area) => (overlap(saved, area) > (chosen ? overlap(saved, chosen) : 0) ? area : chosen),
    null,
  )
  return best === null ? { width: saved.width, height: saved.height } : fitted(saved, best)
}

export const readBounds = (profile: string): Bounds | null => {
  try {
    const parsed: unknown = JSON.parse(fs.readFileSync(path.join(profile, FILE), "utf8"))
    return isBounds(parsed) ? parsed : null
  } catch {
    return null
  }
}

export const writeBounds = (profile: string, bounds: Bounds) => {
  try {
    fs.mkdirSync(profile, { recursive: true })
    fs.writeFileSync(path.join(profile, FILE), JSON.stringify(bounds))
  } catch {}
}
