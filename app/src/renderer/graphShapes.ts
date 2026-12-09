import type { NodeShape } from "../generated/mozaic_ui.ts"
import { NODE } from "./graph.ts"

const EDGE = 0.75
const SLANT = 13
const CORNER = 15
const ARCH = 5.25
const RING = 3.75

const rounded = (w: number, r: number) => {
  const inner = r - EDGE
  const [right, bottom] = [w - EDGE, NODE.h - EDGE]
  return `M${r} ${EDGE} H${w - r} A${inner} ${inner} 0 0 1 ${right} ${r} V${NODE.h - r} A${inner} ${inner} 0 0 1 ${w - r} ${bottom} H${r} A${inner} ${inner} 0 0 1 ${EDGE} ${NODE.h - r} V${r} A${inner} ${inner} 0 0 1 ${r} ${EDGE} Z`
}

const ellipse = (w: number, inset: number) => {
  const [rx, ry] = [w / 2 - inset, NODE.h / 2 - inset]
  return `M${w / 2 - rx} ${NODE.h / 2} A${rx} ${ry} 0 1 1 ${w / 2 + rx} ${NODE.h / 2} A${rx} ${ry} 0 1 1 ${w / 2 - rx} ${NODE.h / 2} Z`
}

const polygon = (points: readonly (readonly [number, number])[]) =>
  `M${points.map(([x, y]) => `${x} ${y}`).join(" L")} Z`

export const outlines = (shape: NodeShape, w: number): readonly string[] => {
  const [right, bottom, middle] = [w - EDGE, NODE.h - EDGE, NODE.h / 2]
  switch (shape) {
    case "rectangle":
      return [
        polygon([
          [EDGE, EDGE],
          [right, EDGE],
          [right, bottom],
          [EDGE, bottom],
        ]),
      ]
    case "roundEdges":
      return [rounded(w, 5)]
    case "stadium":
      return [rounded(w, NODE.h / 2)]
    case "subroutine":
      return [
        polygon([
          [EDGE, EDGE],
          [right, EDGE],
          [right, bottom],
          [EDGE, bottom],
        ]),
        `M9 ${EDGE} V${bottom} M${w - 9} ${EDGE} V${bottom}`,
      ]
    case "cylinder":
      return [
        `M${EDGE} 6 A${w / 2 - EDGE} ${ARCH} 0 0 1 ${right} 6 V34 A${w / 2 - EDGE} ${ARCH} 0 0 1 ${EDGE} 34 Z`,
        `M${EDGE} 6 A${w / 2 - EDGE} ${ARCH} 0 0 0 ${right} 6`,
      ]
    case "circle":
      return [ellipse(w, EDGE)]
    case "doubleCircle":
      return [ellipse(w, EDGE), ellipse(w, RING + EDGE)]
    case "asymmetric":
      return [
        polygon([
          [EDGE, EDGE],
          [right, EDGE],
          [right, bottom],
          [EDGE, bottom],
          [CORNER - 1, middle],
        ]),
      ]
    case "rhombus":
      return [
        polygon([
          [EDGE, middle],
          [w / 2, EDGE],
          [right, middle],
          [w / 2, bottom],
        ]),
      ]
    case "hexagon":
      return [
        polygon([
          [EDGE, middle],
          [CORNER, EDGE],
          [w - CORNER, EDGE],
          [right, middle],
          [w - CORNER, bottom],
          [CORNER, bottom],
        ]),
      ]
    case "parallelogram":
      return [
        polygon([
          [SLANT, EDGE],
          [right, EDGE],
          [w - SLANT, bottom],
          [EDGE, bottom],
        ]),
      ]
    case "parallelogramAlt":
      return [
        polygon([
          [EDGE, EDGE],
          [w - SLANT, EDGE],
          [right, bottom],
          [SLANT, bottom],
        ]),
      ]
    case "trapezoid":
      return [
        polygon([
          [CORNER, EDGE],
          [w - CORNER, EDGE],
          [right, bottom],
          [EDGE, bottom],
        ]),
      ]
    case "trapezoidAlt":
      return [
        polygon([
          [EDGE, EDGE],
          [right, EDGE],
          [w - CORNER, bottom],
          [CORNER, bottom],
        ]),
      ]
  }
}
