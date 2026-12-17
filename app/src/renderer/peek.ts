import type { WantedPanel } from "./panels.ts"

export type Frame = { readonly left: number; readonly top: number; readonly width: number; readonly height: number }

const INSET = 28
const LEAST = { width: 420, height: 280 }
const FALLBACK = { width: 640, height: 420 }

const clamped = (value: number, low: number, high: number) => Math.max(low, Math.min(value, high))

export const peekFrame = (origin: Frame | null, screen: { readonly width: number; readonly height: number }): Frame => {
  const width = clamped(origin ? origin.width - 2 * INSET : FALLBACK.width, LEAST.width, screen.width - 2 * INSET)
  const height = clamped(origin ? origin.height - 2 * INSET : FALLBACK.height, LEAST.height, screen.height - 2 * INSET)
  const left = origin ? origin.left + INSET : (screen.width - width) / 2
  const top = origin ? origin.top + INSET : (screen.height - height) / 2
  return {
    left: clamped(left, INSET / 2, screen.width - width - INSET / 2),
    top: clamped(top, INSET / 2, screen.height - height - INSET / 2),
    width,
    height,
  }
}

export const peekTitle = (key: string | null, line: number | null, fallback: string) => {
  const name = key?.split("/").pop()
  if (!name) return fallback
  return line === null ? name : `${name} · line ${line}`
}

export const overPeek = (
  wanted: WantedPanel,
  sheet: { readonly panel: string | null; readonly beside: string | null } | null,
): WantedPanel => (sheet?.panel != null && sheet.panel === wanted.beside ? { ...wanted, beside: sheet.beside } : wanted)
