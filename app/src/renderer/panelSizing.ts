import { type PanelSize, TITLE_H } from "./canvas.ts"
import { FILE, SKETCH, TERMINAL } from "./kinds.ts"

export type Sizing = "fixed" | "fitToContent"

export const SMALLEST_NEW: PanelSize = { w: 360, h: 220 }

const LINE_H = 20
const CHAR_W = 8
const MOST_CHARS = 120
const FILE_PADDING = { w: 96, h: 32 }
const TERMINAL_CONTENT: PanelSize = { w: 680, h: 520 }
const SKETCH_BLOCK_H = 84
const SKETCH_W = 560
const SKETCH_PADDING = 48

const within = (least: number, wanted: number, most: number) => Math.min(most, Math.max(Math.min(least, most), wanted))

export const sizedFor = (sizing: Sizing, most: PanelSize, content: PanelSize | undefined): PanelSize =>
  sizing === "fixed" || content === undefined
    ? most
    : { w: within(SMALLEST_NEW.w, content.w, most.w), h: within(SMALLEST_NEW.h, content.h, most.h) }

export const fileContent = (text: string): PanelSize => {
  const lines = text.replace(/\n$/, "").split("\n")
  const longest = Math.min(MOST_CHARS, Math.max(...lines.map((line) => line.length)))
  return { w: longest * CHAR_W + FILE_PADDING.w, h: TITLE_H + lines.length * LINE_H + FILE_PADDING.h }
}

export const sketchContent = (blocks: number): PanelSize => ({
  w: SKETCH_W,
  h: TITLE_H + blocks * SKETCH_BLOCK_H + SKETCH_PADDING,
})

export const terminalContent = (): PanelSize => TERMINAL_CONTENT

export type Measure = {
  readonly kind: string
  readonly fileText: () => Promise<string>
  readonly sketchBlocks: () => Promise<number>
}

export const contentOf = async ({ kind, fileText, sketchBlocks }: Measure): Promise<PanelSize | undefined> => {
  try {
    if (kind === FILE) return fileContent(await fileText())
    if (kind === SKETCH) return sketchContent(await sketchBlocks())
  } catch {
    return undefined
  }
  return kind === TERMINAL ? terminalContent() : undefined
}
