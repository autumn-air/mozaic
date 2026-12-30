import { type PanelSize, TITLE_H } from "./canvas.ts"
import { AGENT, CLAUDE, FILE, SKETCH, TERMINAL, WEB } from "./kinds.ts"

export type Sizing = "fixed" | "fitToContent"

export type SizeKind = "terminal" | "file" | "sketch" | "webPage" | "claude" | "apps"

export type Fitting = { readonly sizing: Sizing; readonly most: PanelSize }

export type Sizes = Readonly<Record<SizeKind, Fitting>>

type KindSetting = {
  readonly opens: Sizing
  readonly width: number
  readonly height: number
  readonly text: number
  readonly chosen?: boolean | null
}

export type SizeSettings = {
  readonly panelSizing: Sizing
  readonly panelWidth: number
  readonly panelHeight: number
  readonly textSize: number
  readonly panelSizes: Readonly<Record<SizeKind, KindSetting>>
}

export const SIZE_KINDS: readonly SizeKind[] = ["terminal", "file", "sketch", "webPage", "claude", "apps"]

const STARTING = { opens: "fixed", width: 720, height: 460 } as const

const LEGACY: Fitting = { sizing: "fixed", most: { w: STARTING.width, h: STARTING.height } }

const KINDS: ReadonlyMap<string, SizeKind> = new Map([
  [TERMINAL, "terminal"],
  [FILE, "file"],
  [SKETCH, "sketch"],
  [WEB, "webPage"],
])

const ofClaude = (kind: string) => [AGENT, CLAUDE].some((pkg) => kind === pkg || kind.startsWith(`${pkg}/`))

export const sizeKindOf = (kind: string): SizeKind => KINDS.get(kind) ?? (ofClaude(kind) ? "claude" : "apps")

const isStarting = ({ opens, width, height, chosen }: Omit<KindSetting, "text">) =>
  !chosen && opens === STARTING.opens && width === STARTING.width && height === STARTING.height

export const sizesOf = (settings: SizeSettings | undefined): Sizes => {
  const legacy: Fitting = settings
    ? { sizing: settings.panelSizing, most: { w: settings.panelWidth, h: settings.panelHeight } }
    : LEGACY
  const fitting = (kind: SizeKind): Fitting => {
    const own = settings?.panelSizes[kind]
    return own && !isStarting(own) ? { sizing: own.opens, most: { w: own.width, h: own.height } } : legacy
  }
  return Object.fromEntries(SIZE_KINDS.map((kind) => [kind, fitting(kind)])) as Sizes
}

export type Remembered = {
  readonly kind: string
  readonly key: string
  readonly width: number
  readonly height: number
}

export const rememberedSize = (
  sizes: readonly Remembered[],
  kind: string,
  key: string | null | undefined,
): PanelSize | undefined => {
  const found = key ? sizes.find((each) => each.kind === kind && each.key === key) : undefined
  return found && { w: found.width, h: found.height }
}

export const kindTextsOf = (settings: SizeSettings | undefined): Readonly<Record<SizeKind, number>> =>
  Object.fromEntries(SIZE_KINDS.map((kind) => [kind, (settings?.panelSizes[kind]?.text ?? 100) / 100])) as Record<
    SizeKind,
    number
  >

export const textScope = (panel: string, kind: string | undefined, key: string | undefined): string =>
  kind !== undefined && key !== undefined ? `${kind} ${key}` : panel

export const fittingFor = (sizes: Sizes, kind: string): Fitting => sizes[sizeKindOf(kind)]

export const newPanelSize = (
  sizes: Sizes,
  remembered: readonly Remembered[],
  kind: string,
  key: string | null | undefined,
): PanelSize => rememberedSize(remembered, kind, key) ?? fittingFor(sizes, kind).most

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
