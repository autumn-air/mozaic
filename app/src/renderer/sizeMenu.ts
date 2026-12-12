import type { PanelSize, Rect } from "./canvas.ts"
import { type SizeKind, sizedFor, sizeKindOf } from "./panelSizing.ts"
import type { MenuChoice } from "./textMenu.ts"

export const NARROW_WIDTH = 480

export const WIDE_WIDTH = 1080

export const MOST_FITTED: PanelSize = { w: 2400, h: 1600 }

export type QuickSize = "narrow" | "wide" | "tall" | "fit"

const KIND_NAMES: Readonly<Record<SizeKind, string>> = {
  terminal: "terminals",
  file: "files",
  sketch: "sketches",
  webPage: "web pages",
  claude: "Claude's panels",
  apps: "apps",
}

const FITTED: ReadonlySet<SizeKind> = new Set(["terminal", "file", "sketch"])

export const fitsContent = (kind: string) => FITTED.has(sizeKindOf(kind))

export const quickRect = (rect: Rect, quick: QuickSize, view: PanelSize, content?: PanelSize): Rect => {
  if (quick === "narrow") return { ...rect, w: NARROW_WIDTH }
  if (quick === "wide") return { ...rect, w: WIDE_WIDTH }
  if (quick === "tall") return { ...rect, h: Math.round(view.h) }
  if (content === undefined) return rect
  const fitted = sizedFor("fitToContent", MOST_FITTED, content)
  return { ...rect, w: fitted.w, h: fitted.h }
}

export const sizeChoice = (
  kind: string,
  rect: Rect | undefined,
  onQuick: (quick: QuickSize) => void,
  onUse: () => void,
): MenuChoice => ({
  label: "Size",
  choices: [
    { label: "Narrow", description: `${NARROW_WIDTH} wide`, run: () => onQuick("narrow") },
    { label: "Wide", description: `${WIDE_WIDTH} wide`, run: () => onQuick("wide") },
    { label: "Tall", description: "to the view's height", run: () => onQuick("tall") },
    ...(fitsContent(kind) ? [{ label: "Fit to content", run: () => onQuick("fit") }] : []),
    {
      label: `Use this size for new ${KIND_NAMES[sizeKindOf(kind)]}`,
      description: rect ? `${Math.round(rect.w)} × ${Math.round(rect.h)}` : null,
      run: onUse,
    },
  ],
})
