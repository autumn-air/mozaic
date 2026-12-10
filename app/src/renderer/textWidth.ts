import { estimated, type Measure } from "./graph.ts"

const measuredWidths = new Map<string, number>()
let pen: CanvasRenderingContext2D | null | undefined

const nodeFont = () => {
  const style = getComputedStyle(document.documentElement)
  return `400 ${style.getPropertyValue("--text-detail").trim() || "12px"} ${style.getPropertyValue("--font-ui").trim() || "sans-serif"}`
}

const penFor = () => {
  if (pen === undefined) {
    pen = document.createElement("canvas").getContext("2d")
    if (pen) pen.font = nodeFont()
  }
  return pen
}

export const nodeTextWidth: Measure = (text) => {
  const known = measuredWidths.get(text)
  if (known !== undefined) return known
  const drawing = penFor()
  const width = drawing ? drawing.measureText(text).width : estimated(text)
  measuredWidths.set(text, width)
  return width
}
