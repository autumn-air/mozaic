declare global {
  interface Window {
    mozaic: { snap(name: string): Promise<void>; quit(): void }
  }
}

type Run = { cells: number; fg: number; bg: number; flags: number; text: string }

const Flag = {
  inverse: 1,
  bold: 2,
  italic: 4,
  underline: 8,
  wideChar: 32,
  dim: 128,
  hidden: 256,
  strikeout: 512,
} as const

const latte = {
  ansi: [
    "#5c5f77", "#d20f39", "#40a02b", "#df8e1d", "#1e66f5", "#ea76cb", "#179299", "#acb0be",
    "#6c6f85", "#de293e", "#49af3d", "#eea02d", "#456eff", "#fe85d8", "#2d9fa8", "#bcc0cc",
  ],
  foreground: "#4c4f69",
  background: "#eff1f5",
  cursor: "#dc8a78",
  dimForeground: "#6c6f85",
}

const cubeLevels = [0, 95, 135, 175, 215, 255]
const hex = (r: number, g: number, b: number) => `rgb(${r},${g},${b})`

function color(packed: number): string {
  const tag = packed >>> 24
  const value = packed & 0xffffff
  if (tag === 2) return hex(value >> 16, (value >> 8) & 0xff, value & 0xff)
  if (tag === 1) {
    if (value < 16) return latte.ansi[value]
    if (value < 232) {
      const i = value - 16
      return hex(cubeLevels[Math.floor(i / 36)], cubeLevels[Math.floor(i / 6) % 6], cubeLevels[i % 6])
    }
    const gray = 8 + 10 * (value - 232)
    return hex(gray, gray, gray)
  }
  if (value < 16) return latte.ansi[value]
  if (value >= 259 && value <= 266) return latte.ansi[value - 259]
  return { 256: latte.foreground, 257: latte.background, 258: latte.cursor, 267: latte.foreground, 268: latte.dimForeground }[value] ?? latte.foreground
}

const scenario = new URLSearchParams(location.search).has("scenario")
const canvas = document.getElementById("screen") as HTMLCanvasElement
const hud = document.getElementById("hud") as HTMLDivElement
const ctx = canvas.getContext("2d", { alpha: false })!
const fontSize = 13
const fontFamily = `"SF Mono", Menlo, monospace`
const pad = 10
ctx.font = `${fontSize}px ${fontFamily}`
const cellWidth = ctx.measureText("M").width
const cellHeight = Math.ceil(fontSize * 1.4)
const baseline = Math.round(cellHeight * 0.74)

let columns = 0
let rows: Run[][] = []
let dirty = new Set<number>()
let cursor = { line: 0, column: 0, visible: true }

function fit() {
  const dpr = devicePixelRatio
  canvas.width = Math.floor(innerWidth * dpr)
  canvas.height = Math.floor(innerHeight * dpr)
  canvas.style.width = `${innerWidth}px`
  canvas.style.height = `${innerHeight}px`
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
  ctx.fillStyle = latte.background
  ctx.fillRect(0, 0, innerWidth, innerHeight)
  columns = Math.max(2, Math.floor((innerWidth - pad * 2) / cellWidth))
  const lineCount = Math.max(1, Math.floor((innerHeight - pad * 2) / cellHeight))
  rows = Array.from({ length: lineCount }, () => [])
  return { columns, rows: lineCount }
}

const decoder = new TextDecoder()

function apply(buffer: ArrayBuffer) {
  const view = new DataView(buffer)
  let at = 0
  const u8 = () => view.getUint8(at++)
  const u16 = () => ((at += 2), view.getUint16(at - 2, true))
  const u32 = () => ((at += 4), view.getUint32(at - 4, true))
  if (u8() !== 2) throw new Error("unknown frame version")
  u16()
  u16()
  const previousCursorLine = cursor.line
  cursor = { line: u16(), column: u16(), visible: false }
  const flags = u8()
  cursor.visible = (flags & 1) !== 0
  dirty.add(previousCursorLine)
  dirty.add(cursor.line)
  const lineCount = u16()
  for (let l = 0; l < lineCount; l++) {
    const line = u16()
    const runCount = u16()
    const runs: Run[] = []
    for (let r = 0; r < runCount; r++) {
      const cells = u16()
      const fg = u32()
      const bg = u32()
      const runFlags = u16()
      const length = u16()
      const text = decoder.decode(new Uint8Array(buffer, at, length))
      at += length
      runs.push({ cells, fg, bg, flags: runFlags, text })
    }
    if (line < rows.length) {
      rows[line] = runs
      dirty.add(line)
    }
  }
}

const isAscii = (text: string) => /^[\x20-\x7e]*$/.test(text)

function drawRow(line: number) {
  const y = pad + line * cellHeight
  ctx.fillStyle = latte.background
  ctx.fillRect(pad, y, columns * cellWidth, cellHeight)
  let column = 0
  for (const run of rows[line] ?? []) {
    const inverse = (run.flags & Flag.inverse) !== 0
    const fg = color(inverse ? run.bg : run.fg)
    const bg = color(inverse ? run.fg : run.bg)
    const x = pad + column * cellWidth
    if (bg !== latte.background || inverse) {
      ctx.fillStyle = bg
      ctx.fillRect(x, y, run.cells * cellWidth, cellHeight)
    }
    if (run.text.trim() && !(run.flags & Flag.hidden)) {
      ctx.font = `${run.flags & Flag.italic ? "italic " : ""}${run.flags & Flag.bold ? "600 " : ""}${fontSize}px ${fontFamily}`
      ctx.fillStyle = fg
      ctx.globalAlpha = run.flags & Flag.dim ? 0.6 : 1
      if (isAscii(run.text)) {
        ctx.fillText(run.text, x, y + baseline)
      } else {
        const step = run.flags & Flag.wideChar ? 2 : 1
        let i = 0
        for (const char of run.text) ctx.fillText(char, x + i++ * step * cellWidth, y + baseline)
      }
      ctx.globalAlpha = 1
      if (run.flags & Flag.underline) ctx.fillRect(x, y + baseline + 2, run.cells * cellWidth, 1)
      if (run.flags & Flag.strikeout) ctx.fillRect(x, y + cellHeight / 2, run.cells * cellWidth, 1)
    }
    column += run.cells
  }
  if (cursor.visible && line === cursor.line) {
    ctx.globalAlpha = 0.55
    ctx.fillStyle = latte.cursor
    ctx.fillRect(pad + cursor.column * cellWidth, y, cellWidth, cellHeight)
    ctx.globalAlpha = 1
  }
}

type PhaseStats = { frames: number; bytes: number; applyMs: number[]; drawMs: number[]; rafMs: number[]; firstFrame: number; lastFrame: number }
const newPhase = (): PhaseStats => ({ frames: 0, bytes: 0, applyMs: [], drawMs: [], rafMs: [], firstFrame: 0, lastFrame: 0 })
let phase = newPhase()
const report: Record<string, unknown> = {}

const percentiles = (values: number[]) => {
  const sorted = [...values].sort((a, b) => a - b)
  const at = (p: number) => Number((sorted[Math.floor((sorted.length - 1) * p)] ?? 0).toFixed(2))
  return { count: sorted.length, p50: at(0.5), p95: at(0.95), max: at(1) }
}

function closePhase(name: string) {
  report[name] = {
    framesReceived: phase.frames,
    kilobytes: Math.round(phase.bytes / 1024),
    applyMs: percentiles(phase.applyMs),
    drawMs: percentiles(phase.drawMs),
    rafIntervalMs: percentiles(phase.rafMs),
    rafOver25ms: phase.rafMs.filter((ms) => ms > 25).length,
    activeMs: Math.round(phase.lastFrame - phase.firstFrame),
    activeFps: phase.frames > 1 ? Math.round(((phase.frames - 1) * 1000) / (phase.lastFrame - phase.firstFrame)) : 0,
  }
  phase = newPhase()
}

let lastRaf = 0
function frameLoop(now: number) {
  if (lastRaf) phase.rafMs.push(now - lastRaf)
  lastRaf = now
  if (dirty.size > 0) {
    const started = performance.now()
    for (const line of dirty) if (line < rows.length) drawRow(line)
    dirty = new Set()
    phase.drawMs.push(performance.now() - started)
  }
  requestAnimationFrame(frameLoop)
}
requestAnimationFrame(frameLoop)

const nextPaint = () => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())))

function connect() {
  const ws = new WebSocket("ws://127.0.0.1:7777")
  ws.binaryType = "arraybuffer"
  ws.onopen = () => {
    const size = fit()
    ws.send(JSON.stringify({ type: "hello", ...size }))
    hud.textContent = `${size.columns}×${size.rows}`
  }
  ws.onerror = () => setTimeout(connect, 200)
  ws.onmessage = async (event) => {
    if (typeof event.data !== "string") {
      const started = performance.now()
      apply(event.data)
      phase.applyMs.push(performance.now() - started)
      phase.frames++
      phase.firstFrame ||= started
      phase.lastFrame = started
      phase.bytes += event.data.byteLength
      return
    }
    const message = JSON.parse(event.data)
    if (message.type !== "checkpoint") return
    closePhase(message.name)
    await nextPaint()
    await window.mozaic.snap(message.name)
    phase = newPhase()
    lastRaf = 0
    if (message.name === "done") {
      ws.send(JSON.stringify({ type: "metrics", report }))
      setTimeout(() => window.mozaic.quit(), 300)
    }
  }
  addEventListener("resize", () => {
    const size = fit()
    ws.send(JSON.stringify({ type: "resize", ...size }))
    hud.textContent = `${size.columns}×${size.rows}`
  })
  addEventListener("keydown", (event) => {
    if (event.metaKey || ["Shift", "Control", "Alt", "Meta", "CapsLock"].includes(event.key)) return
    event.preventDefault()
    ws.send(JSON.stringify({ type: "key", key: event.key, ctrl: event.ctrlKey, alt: event.altKey, shift: event.shiftKey }))
  })
}

if (scenario) hud.textContent = "scenario"
connect()

export {}
