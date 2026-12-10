export const HOVER_DELAY = 500

export const WARM_FOR = 300

const GAP = 6

const EDGE = 4

type Rect = { readonly left: number; readonly top: number; readonly right: number; readonly bottom: number }

type Size = { readonly width: number; readonly height: number }

type Edges = { readonly right: number; readonly bottom: number }

export const delayFor = (how: "hover" | "focus", now: number, hiddenAt: number) =>
  how === "focus" || now - hiddenAt < WARM_FOR ? 0 : HOVER_DELAY

export const placedTip = (target: Rect, size: Size, { right, bottom }: Edges) => {
  const centered = (target.left + target.right) / 2 - size.width / 2
  const below = target.bottom + GAP
  return {
    x: Math.max(EDGE, Math.min(centered, right - size.width)),
    y: below + size.height <= bottom ? below : Math.max(EDGE, target.top - GAP - size.height),
  }
}
