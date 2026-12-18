import type { WantedPanel } from "./panels.ts"

export type Frame = { readonly left: number; readonly top: number; readonly width: number; readonly height: number }

const INSET = 28
const LEAST = { width: 420, height: 280 }
const FALLBACK = { width: 640, height: 420 }

const clamped = (value: number, low: number, high: number) => Math.max(low, Math.min(value, high))

const overlaps = (a: Frame, b: Frame) =>
  a.left < b.left + b.width && b.left < a.left + a.width && a.top < b.top + b.height && b.top < a.top + a.height

export const peekFrame = (origin: Frame | null, area: Frame): Frame => {
  const under = origin !== null && overlaps(origin, area) ? origin : null
  const width = clamped(under ? under.width - 2 * INSET : FALLBACK.width, LEAST.width, area.width - 2 * INSET)
  const height = clamped(under ? under.height - 2 * INSET : FALLBACK.height, LEAST.height, area.height - 2 * INSET)
  const left = under ? under.left + INSET : area.left + (area.width - width) / 2
  const top = under ? under.top + INSET : area.top + (area.height - height) / 2
  return {
    left: clamped(left, area.left + INSET / 2, area.left + area.width - width - INSET / 2),
    top: clamped(top, area.top + INSET / 2, area.top + area.height - height - INSET / 2),
    width,
    height,
  }
}

export const workArea = (): Frame => {
  const area = document.querySelector(".workspace-body") ?? document.querySelector(".workspace")
  if (!area) return { left: 0, top: 0, width: innerWidth, height: innerHeight }
  const { left, top, width, height } = area.getBoundingClientRect()
  return { left, top, width, height }
}

export const keptIn = (
  at: { readonly left: number; readonly top: number },
  size: { readonly width: number; readonly height: number },
  area: Frame,
) => ({
  left: clamped(at.left, area.left + INSET / 2, area.left + area.width - size.width - INSET / 2),
  top: clamped(at.top, area.top + INSET / 2, area.top + area.height - size.height - INSET / 2),
})

export const peekTitle = (key: string | null, line: number | null, fallback: string) => {
  const name = key?.split("/").pop()
  if (!name) return fallback
  return line === null ? name : `${name} · line ${line}`
}

export const overPeek = (
  wanted: WantedPanel,
  sheet: { readonly panel: string | null; readonly beside: string | null } | null,
): WantedPanel => (sheet?.panel != null && sheet.panel === wanted.beside ? { ...wanted, beside: sheet.beside } : wanted)

export const peekShownIn = (peek: { readonly workspace: string } | undefined, workspace: string | null) =>
  peek === undefined || peek.workspace === workspace
