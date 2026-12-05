import type { DockingSide } from "./apps.ts"

export const SIDEBAR_MIN = 240
export const SIDEBAR_MAX = 720
export const SIDEBAR_STEP = 16

export type SidebarWidths = { readonly left?: number; readonly right?: number }

export const clampedWidth = (width: number, windowWidth: number) =>
  Math.round(Math.max(SIDEBAR_MIN, Math.min(width, SIDEBAR_MAX, windowWidth / 2)))

export const draggedWidth = (side: DockingSide, start: number, from: number, to: number) =>
  side === "right" ? start + from - to : start + to - from

export const withWidth = (widths: SidebarWidths, side: DockingSide, width: number | undefined): SidebarWidths => {
  const kept = Object.entries(widths).filter(([each]) => each !== side)
  return Object.fromEntries(width === undefined ? kept : [...kept, [side, width]])
}

export const sidebarStyle = (widths: SidebarWidths): Record<string, string> =>
  Object.fromEntries(
    Object.entries(widths).map(([side, width]) => [side === "left" ? "--left" : "--right", `${width}px`]),
  )
