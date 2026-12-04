const VERSION = 3
const CURSOR_VISIBLE = 1
const ALT_SCREEN = 2
const FULL = 4
const EMPTY_INPUT = 32
const MOUSE_SHIFT = 3
const MOUSE_BITS = 0b11
const MOUSE_MODES = ["off", "clicks", "drag", "motion"] as const

export type MouseMode = (typeof MOUSE_MODES)[number]

export type Run = { cells: number; fg: number; bg: number; flags: number; text: string }

export type Cursor = { line: number; column: number; visible: boolean }

export type Frame = {
  columns: number
  rows: number
  cursor: Cursor
  altScreen: boolean
  liveTop: number
  mouse: MouseMode
  emptyInput: boolean
  full: boolean
  lines: { line: number; runs: Run[] }[]
}

const utf8 = new TextDecoder("utf-8", { fatal: true })

const reader = (bytes: Uint8Array) => {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  let at = 0
  const take = (count: number) => {
    if (at + count > bytes.byteLength) throw new Error(`the frame ends ${at + count - bytes.byteLength} bytes early`)
    at += count
    return at - count
  }
  return {
    u8: () => view.getUint8(take(1)),
    u16: () => view.getUint16(take(2), true),
    u32: () => view.getUint32(take(4), true),
    text: (length: number) => utf8.decode(bytes.subarray(take(length), at)),
    left: () => bytes.byteLength - at,
  }
}

export const decodeFrame = (bytes: Uint8Array): Frame => {
  const read = reader(bytes)
  const version = read.u8()
  if (version !== VERSION) throw new Error(`frame version ${version}, expected ${VERSION}`)
  const columns = read.u16()
  const rows = read.u16()
  const line = read.u16()
  const column = read.u16()
  const flags = read.u8()
  const liveTop = read.u16()
  const lines: Frame["lines"] = []
  for (let count = read.u16(); count > 0; count--) {
    const at = read.u16()
    const runs: Run[] = []
    for (let runCount = read.u16(); runCount > 0; runCount--) {
      const cells = read.u16()
      const fg = read.u32()
      const bg = read.u32()
      const runFlags = read.u16()
      runs.push({ cells, fg, bg, flags: runFlags, text: read.text(read.u16()) })
    }
    lines.push({ line: at, runs })
  }
  if (read.left() > 0) throw new Error(`${read.left()} bytes after the frame`)
  return {
    columns,
    rows,
    cursor: { line, column, visible: (flags & CURSOR_VISIBLE) !== 0 },
    altScreen: (flags & ALT_SCREEN) !== 0,
    liveTop,
    mouse: MOUSE_MODES[(flags >> MOUSE_SHIFT) & MOUSE_BITS] ?? "off",
    emptyInput: (flags & EMPTY_INPUT) !== 0,
    full: (flags & FULL) !== 0,
    lines,
  }
}

export const splitAttached = (bytes: Uint8Array) => ({
  attach: new DataView(bytes.buffer, bytes.byteOffset, 4).getUint32(0, true),
  frame: bytes.subarray(4),
})
