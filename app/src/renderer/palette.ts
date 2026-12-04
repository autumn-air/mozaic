export type Palette = {
  ansi: readonly string[]
  foreground: string
  background: string
  cursor: string
  selection: string
  dimForeground: string
}

export const fallbackPalette: Palette = {
  ansi: [
    "#51576d",
    "#e78284",
    "#a6d189",
    "#e5c890",
    "#8caaee",
    "#f4b8e4",
    "#81c8be",
    "#b5bfe2",
    "#626880",
    "#e67172",
    "#8ec772",
    "#d9ba73",
    "#7b9ef0",
    "#f2a4db",
    "#5abfb5",
    "#a5adce",
  ],
  foreground: "#c6d0f5",
  background: "#262938",
  cursor: "#f2d5cf",
  selection: "#51576d",
  dimForeground: "#a5adce",
}

const INDEXED = 1
const RGB = 2
const CUBE = [0, 95, 135, 175, 215, 255]
const BACKGROUND = 257
const CURSOR = 258
const DIM_BLACK = 259
const DIM_WHITE = 266
const DIM_FOREGROUND = 268

const rgb = (r: number, g: number, b: number) => `rgb(${r},${g},${b})`

const indexed = (palette: Palette, index: number) => {
  if (index < 16) return palette.ansi[index] ?? palette.foreground
  if (index < 232) {
    const cube = index - 16
    return rgb(CUBE[Math.floor(cube / 36)] ?? 0, CUBE[Math.floor(cube / 6) % 6] ?? 0, CUBE[cube % 6] ?? 0)
  }
  const gray = 8 + 10 * (index - 232)
  return rgb(gray, gray, gray)
}

const named = (palette: Palette, name: number) => {
  if (name < 16) return palette.ansi[name] ?? palette.foreground
  if (name >= DIM_BLACK && name <= DIM_WHITE) return palette.ansi[name - DIM_BLACK] ?? palette.dimForeground
  switch (name) {
    case BACKGROUND:
      return palette.background
    case CURSOR:
      return palette.cursor
    case DIM_FOREGROUND:
      return palette.dimForeground
    default:
      return palette.foreground
  }
}

export const color = (palette: Palette, packed: number) => {
  const tag = packed >>> 24
  const value = packed & 0xffffff
  if (tag === RGB) return rgb(value >> 16, (value >> 8) & 0xff, value & 0xff)
  if (tag === INDEXED) return indexed(palette, value)
  return named(palette, value)
}
