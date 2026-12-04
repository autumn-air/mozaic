declare global {
  interface Window {
    mozaic: { snap(name: string): Promise<void>; quit(): void; openExternal(url: string): void; notify(title: string, body: string): void }
  }
}

import { Schema } from "effect"
import { marked } from "marked"
import hljs from "highlight.js"
import type { LanguageFn } from "highlight.js"

const wit: LanguageFn = (hljs) => ({
  name: "WIT",
  disableAutodetect: true,
  keywords: {
    keyword: "package interface world record variant enum flags resource func type use import export include static constructor as with",
    type: "u8 u16 u32 u64 s8 s16 s32 s64 f32 f64 bool char string list option result tuple future stream borrow own error-context",
  },
  contains: [
    hljs.C_LINE_COMMENT_MODE,
    hljs.C_BLOCK_COMMENT_MODE,
    { scope: "title", match: /[a-z][a-z0-9-]*:[a-z][a-z0-9-]*(\/[a-z][a-z0-9-]*)?(@[0-9][0-9.]*)?/ },
    { scope: "variable", match: /%[a-z][a-z0-9-]*/ },
    { scope: "title.function", match: /[a-z][a-z0-9-]*(?=\s*:\s*func\b)/ },
    { scope: "title.class", match: /(?<=\b(?:record|variant|enum|flags|resource|interface|world|type)\s+)[a-z][a-z0-9-]*/ },
    { scope: "punctuation", match: /->|[<>(){},;:=]/ },
  ],
})
hljs.registerLanguage("wit", wit)
hljs.configure({
  languages: ["typescript", "javascript", "rust", "bash", "shell", "json", "yaml", "ini", "python", "go", "swift", "csharp", "java", "kotlin", "css", "xml", "sql", "diff", "dockerfile", "makefile", "markdown", "c", "cpp"],
})
import { Event, StreamState, type AgentPart, type AgentTool, type AgentTurnFinished, type BlockFinished, type SessionStarted, type StyledRun } from "./generated/blocks_events.ts"

type Run = { cells: number; fg: number; bg: number; flags: number; text: string }

const strict = { onExcessProperty: "error" } as const
const decodeEvent = Schema.decodeUnknownSync(Event, strict)
const decodeState = Schema.decodeUnknownSync(StreamState, strict)

const Flag = { inverse: 1, bold: 2, italic: 4, underline: 8, wideChar: 32, dim: 128, hidden: 256, strikeout: 512 } as const

const palettes = {
  light: {
    ansi: [
      "#5c5f77", "#d20f39", "#40a02b", "#df8e1d", "#1e66f5", "#ea76cb", "#179299", "#acb0be",
      "#6c6f85", "#de293e", "#49af3d", "#eea02d", "#456eff", "#fe85d8", "#2d9fa8", "#bcc0cc",
    ],
    foreground: "#4c4f69",
    background: "#eff1f5",
    cursor: "#dc8a78",
    dimForeground: "#6c6f85",
  },
  dark: {
    ansi: [
      "#51576d", "#e78284", "#a6d189", "#e5c890", "#8caaee", "#f4b8e4", "#81c8be", "#b5bfe2",
      "#626880", "#e67172", "#8ec772", "#d9ba73", "#7b9ef0", "#f2a4db", "#5abfb5", "#a5adce",
    ],
    foreground: "#c6d0f5",
    background: "#262938",
    cursor: "#f2d5cf",
    dimForeground: "#a5adce",
  },
}

type Theme = keyof typeof palettes

function readTheme(): Theme {
  try {
    const saved = localStorage.getItem("mozaic-theme")
    if (saved === "light" || saved === "dark") return saved
  } catch {}
  return "dark"
}

const theme = readTheme()
document.documentElement.dataset.theme = theme
const terminalColors = palettes[theme]

const cubeLevels = [0, 95, 135, 175, 215, 255]
const rgb = (r: number, g: number, b: number) => `rgb(${r},${g},${b})`

function color(packed: number): string {
  const tag = packed >>> 24
  const value = packed & 0xffffff
  if (tag === 2) return rgb(value >> 16, (value >> 8) & 0xff, value & 0xff)
  if (tag === 1) {
    if (value < 16) return terminalColors.ansi[value]
    if (value < 232) {
      const i = value - 16
      return rgb(cubeLevels[Math.floor(i / 36)], cubeLevels[Math.floor(i / 6) % 6], cubeLevels[i % 6])
    }
    const gray = 8 + 10 * (value - 232)
    return rgb(gray, gray, gray)
  }
  if (value < 16) return terminalColors.ansi[value]
  if (value >= 259 && value <= 266) return terminalColors.ansi[value - 259]
  return { 256: terminalColors.foreground, 257: terminalColors.background, 258: terminalColors.cursor, 267: terminalColors.foreground, 268: terminalColors.dimForeground }[value] ?? terminalColors.foreground
}

const isDefaultBackground = (packed: number) => packed === 257

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T
const stream = $<HTMLElement>("stream")
const blocksEl = $<HTMLDivElement>("blocks")
const live = $<HTMLDivElement>("live")
const canvas = $<HTMLCanvasElement>("screen")
const cwdChip = $<HTMLSpanElement>("cwd")
const runningChip = $<HTMLSpanElement>("running")
const sizeHint = $<HTMLSpanElement>("size")
const ctx = canvas.getContext("2d", { alpha: false })!

const fontSize = 13
const fontFamily = getComputedStyle(document.documentElement).getPropertyValue("--font-mono").trim()
ctx.font = `${fontSize}px ${fontFamily}`
const cellWidth = ctx.measureText("M").width
const cellHeight = Math.round(fontSize * 1.4)
const baseline = Math.round(cellHeight * 0.74)

let columns = 80
let rows: Run[][] = []
let cursor = { line: 0, column: 0, visible: true }
let liveState = { top: 0, fullscreen: false }
let shownRows = 0
let needsFullDraw = true
const dirty = new Set<number>()

function terminalSize() {
  const liveStyle = getComputedStyle(live)
  const horizontalPadding = parseFloat(liveStyle.paddingLeft) + parseFloat(liveStyle.paddingRight)
  const streamStyle = getComputedStyle(stream)
  const width = stream.clientWidth - parseFloat(streamStyle.paddingLeft) - parseFloat(streamStyle.paddingRight) - horizontalPadding
  const height = stream.clientHeight - 16
  columns = Math.max(20, Math.floor(width / cellWidth))
  const lineCount = Math.max(5, Math.floor(height / cellHeight))
  rows = Array.from({ length: lineCount }, () => [])
  needsFullDraw = true
  sizeHint.textContent = `${columns}×${lineCount}`
  return { columns, rows: lineCount }
}

const decoder = new TextDecoder()

function applyFrame(buffer: ArrayBuffer) {
  const view = new DataView(buffer)
  let at = 0
  const u8 = () => view.getUint8(at++)
  const u16 = () => ((at += 2), view.getUint16(at - 2, true))
  const u32 = () => ((at += 4), view.getUint32(at - 4, true))
  if (u8() !== 2) throw new Error("unknown frame version")
  u16()
  u16()
  dirty.add(cursor.line)
  cursor = { line: u16(), column: u16(), visible: false }
  cursor.visible = (u8() & 1) !== 0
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
      const flags = u16()
      const length = u16()
      runs.push({ cells, fg, bg, flags, text: decoder.decode(new Uint8Array(buffer, at, length)) })
      at += length
    }
    if (line < rows.length) {
      rows[line] = runs
      dirty.add(line)
    }
  }
}

const rowHasContent = (runs: Run[]) => runs.some((run) => run.text.trim() !== "" || !isDefaultBackground(run.bg))

function lastRowToShow() {
  if (liveState.fullscreen) return rows.length - 1
  let last = cursor.line
  for (let line = rows.length - 1; line > last; line--) {
    if (rowHasContent(rows[line])) {
      last = line
      break
    }
  }
  return last
}

function sizeCanvas(count: number) {
  const dpr = devicePixelRatio
  const width = columns * cellWidth
  const height = count * cellHeight
  canvas.width = Math.ceil(width * dpr)
  canvas.height = Math.ceil(height * dpr)
  canvas.style.width = `${width}px`
  canvas.style.height = `${height}px`
  ctx.setTransform(1, 0, 0, 1, 0, 0)
  ctx.fillStyle = terminalColors.background
  ctx.fillRect(0, 0, canvas.width, canvas.height)
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
}

const isAscii = (text: string) => /^[\x20-\x7e]*$/.test(text)

function drawRow(line: number) {
  const y = (line - liveState.top) * cellHeight
  ctx.fillStyle = terminalColors.background
  ctx.fillRect(0, y, columns * cellWidth, cellHeight)
  let column = 0
  for (const run of rows[line] ?? []) {
    const inverse = (run.flags & Flag.inverse) !== 0
    const x = column * cellWidth
    if (inverse || !isDefaultBackground(run.bg)) {
      ctx.fillStyle = color(inverse ? run.fg : run.bg)
      ctx.fillRect(x, y, run.cells * cellWidth, cellHeight)
    }
    if (run.text.trim() && !(run.flags & Flag.hidden)) {
      ctx.font = `${run.flags & Flag.italic ? "italic " : ""}${run.flags & Flag.bold ? "600 " : ""}${fontSize}px ${fontFamily}`
      ctx.fillStyle = color(inverse ? run.bg : run.fg)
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
    }
    column += run.cells
  }
  if (cursor.visible && line === cursor.line) {
    ctx.globalAlpha = 0.55
    ctx.fillStyle = terminalColors.cursor
    ctx.fillRect(cursor.column * cellWidth, y, cellWidth, cellHeight)
    ctx.globalAlpha = 1
  }
}

function drawLive() {
  const bottom = lastRowToShow()
  const count = Math.max(1, bottom - liveState.top + 1)
  if (count !== shownRows || needsFullDraw) {
    shownRows = count
    sizeCanvas(count)
    needsFullDraw = false
    for (let line = liveState.top; line <= bottom; line++) drawRow(line)
  } else {
    for (const line of dirty) if (line >= liveState.top && line <= bottom) drawRow(line)
  }
  dirty.clear()
}

function frameLoop() {
  if (dirty.size > 0 || needsFullDraw) drawLive()
  requestAnimationFrame(frameLoop)
}
requestAnimationFrame(frameLoop)

function duration(ms: number) {
  if (ms < 1000) return `${ms} ms`
  if (ms < 60_000) return `${(ms / 1000).toFixed(1)} s`
  return `${Math.floor(ms / 60_000)}m ${Math.round((ms % 60_000) / 1000)}s`
}

const tilde = (path: string, home: string) => (home && path.startsWith(home) ? "~" + path.slice(home.length) : path)
let home = ""

function setCwd(path: string) {
  if (path) cwdChip.textContent = tilde(path, home)
}

const SPACER = 64 | 1024

function logicalLines(lines: BlockFinished["lines"]): StyledRun[][] {
  const joined: StyledRun[][] = []
  let continuing = false
  for (const line of lines) {
    if (continuing) joined[joined.length - 1].push(...line.runs)
    else joined.push([...line.runs])
    continuing = line.wrapped
  }
  return joined.map(trimTrailingBlank)
}

const isBlankRun = (run: StyledRun) => !run.text.trim() && isDefaultBackground(run.bg) && !(run.flags & Flag.inverse)

function trimTrailingBlank(runs: StyledRun[]): StyledRun[] {
  const trimmed = [...runs]
  while (trimmed.length && isBlankRun(trimmed[trimmed.length - 1])) trimmed.pop()
  const last = trimmed[trimmed.length - 1]
  if (last && isDefaultBackground(last.bg) && !(last.flags & Flag.inverse)) trimmed[trimmed.length - 1] = { ...last, text: last.text.trimEnd() }
  return trimmed
}

function styledLine(runs: StyledRun[]) {
  const line = document.createElement("div")
  for (const { text, fg, bg, flags, cells } of runs) {
    const span = document.createElement("span")
    span.textContent = flags & SPACER ? "" : flags & Flag.wideChar ? text : text.padEnd(cells === text.length ? 0 : cells, " ")
    const inverse = (flags & Flag.inverse) !== 0
    if (inverse || fg !== 256) span.style.color = color(inverse ? bg : fg)
    if (inverse || !isDefaultBackground(bg)) span.style.background = color(inverse ? fg : bg)
    if (flags & Flag.bold) span.style.fontWeight = "600"
    if (flags & Flag.italic) span.style.fontStyle = "italic"
    if (flags & Flag.underline) span.style.textDecoration = "underline"
    if (flags & Flag.dim) span.style.opacity = "0.6"
    line.append(span)
  }
  if (!line.textContent?.trim()) line.textContent = " "
  return line
}

const keepOpenKey = "mozaic-keep-open"

function readKeepOpen() {
  try {
    const saved = localStorage.getItem(keepOpenKey)
    const value = Number(saved)
    if (saved !== null && Number.isInteger(value) && value >= 0) return value
  } catch {}
  return 3
}

let keepOpen = readKeepOpen()

function applyAutoCollapse() {
  const blocks = [...blocksEl.querySelectorAll<HTMLElement>(":scope > article.block")]
  blocks.forEach((block, index) => {
    if (block.dataset.userToggled || block.dataset.empty) return
    block.classList.toggle("collapsed", keepOpen > 0 && index < blocks.length - keepOpen)
  })
}

function toggleByHand(block: HTMLElement) {
  block.classList.toggle("collapsed")
  block.dataset.userToggled = "1"
}

const element = <K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}) =>
  Object.assign(document.createElement(tag), props)

function addBlock(block: BlockFinished) {
  const article = element("article", { className: "block" })
  const exit = block.exitCode
  if (exit === 130) article.classList.add("interrupted")
  else if (exit !== null && exit !== 0) article.classList.add("fail")

  const header = document.createElement("header")
  const caret = element("span", { className: "caret", textContent: "▾" })
  const bh = element("div", { className: "bh" })
  bh.append(
    element("code", { className: "cmd", textContent: block.command }),
    element("span", { className: "meta", textContent: `${tilde(block.cwd, home)} · ${duration(block.durationMs)}` })
  )
  const status = element("span", {
    className: exit === 0 ? "chip ok" : exit === 130 ? "chip warn" : "chip bad",
    textContent: exit === 0 ? "✓" : exit === 130 ? "interrupted" : `exit ${exit ?? "?"}`,
  })
  header.append(caret, bh, element("span", { className: "grow" }), status)
  header.addEventListener("click", () => toggleByHand(article))
  article.append(header)

  const lines = logicalLines(block.lines)
  while (lines.length && !lines[lines.length - 1].some((run) => run.text.trim())) lines.pop()
  if (lines.length) {
    const body = element("div", { className: "block-body" })
    const pre = element("pre", { className: "output" })
    pre.append(...lines.map(styledLine))
    body.append(pre)
    article.append(body)
  } else {
    article.classList.add("collapsed")
    article.dataset.empty = "1"
    caret.style.visibility = "hidden"
  }
  blocksEl.append(article)
  applyAutoCollapse()
}

function addDivider(started: SessionStarted) {
  home = started.home
  const first = blocksEl.childElementCount === 0
  const time = new Date(Number(started.startedAtMs)).toLocaleTimeString([], { hour: "numeric", minute: "2-digit", second: "2-digit" })
  blocksEl.append(element("div", { className: "divider", textContent: `${first ? "Shell started" : "Shell restarted"} · ${time}` }))
}

type AgentView = {
  article: HTMLElement
  meta: HTMLElement
  status: HTMLElement
  body: HTMLElement
  asks: Asks
  parts: AgentPart[]
  tools: AgentTool[]
}

type Asks = { root: HTMLElement; current: HTMLElement; toggle: HTMLButtonElement; history: HTMLElement }

function askArea(): Asks {
  const root = element("div", { className: "asks" })
  const current = element("div", { className: "asks-current" })
  const toggle = element("button", { className: "btn ghost sm asks-toggle" })
  const history = element("div", { className: "asks-history" })
  history.hidden = true
  toggle.hidden = true
  toggle.addEventListener("click", () => {
    history.hidden = !history.hidden
    updateAskToggle({ root, current, toggle, history })
  })
  root.append(current, toggle, history)
  return { root, current, toggle, history }
}

function updateAskToggle(asks: Asks) {
  const count = asks.history.childElementCount
  asks.toggle.hidden = count === 0
  asks.toggle.textContent = asks.history.hidden ? `Show ${count} earlier ${count === 1 ? "request" : "requests"}` : "Hide earlier requests"
}

function retireAsk(asks: Asks, box: Element) {
  asks.history.prepend(box)
  updateAskToggle(asks)
}

const looseAsks = askArea()

const agentViews = new Map<number, AgentView>()

function setMarkdown(target: HTMLElement, text: string) {
  target.innerHTML = marked.parse(text, { async: false }) as string
  for (const code of target.querySelectorAll<HTMLElement>("pre code")) {
    const language = [...code.classList].find((name) => name.startsWith("language-"))?.slice("language-".length)
    if (language && !hljs.getLanguage(language)) code.classList.remove(`language-${language}`)
    hljs.highlightElement(code)
  }
}

function renderMarkdown(text: string) {
  const prose = element("div", { className: "agent-text markdown" })
  setMarkdown(prose, text)
  return prose
}

const openTools = new Set<string>()

type PendingAsk = { id: number; title: string; details?: string | null; options: PermissionOption[] }
const toolAsks = new Map<string, PendingAsk>()
const askKeys = new Map<number, string>()
const toolAnswers = new Map<string, string>()
let answerPermission: (id: number, optionId: string) => void = () => {}

function askSection(ask: PendingAsk) {
  const section = element("div", { className: "tool-ask" })
  if (ask.details) {
    const details = element("details", { className: "permission-details" })
    details.append(element("summary", { textContent: "Show details" }))
    const content = element("div", { className: "markdown" })
    setMarkdown(content, ask.details)
    details.append(content)
    details.addEventListener("toggle", () => ((details.firstChild as HTMLElement).textContent = details.open ? "Hide details" : "Show details"))
    section.append(details)
  }
  const options = element("div", { className: "tool-ask-options" })
  for (const option of ask.options) {
    const style = option.kind === "allow_once" ? "btn sm primary" : option.kind.startsWith("allow") ? "btn sm" : "btn sm danger"
    const button = element("button", { className: style, textContent: option.name })
    button.addEventListener("click", () => answerPermission(ask.id, option.optionId))
    options.append(button)
  }
  section.append(options)
  return section
}

type ToolMode = "explain" | "raw"
const toolModeKey = "mozaic-tool-mode"

function readToolMode(): ToolMode {
  try {
    if (localStorage.getItem(toolModeKey) === "raw") return "raw"
  } catch {}
  return "explain"
}

let toolMode = readToolMode()

function section(label: string, text: string) {
  const wrap = element("div", { className: "tool-section" })
  wrap.append(element("div", { className: "tool-label", textContent: label }), element("pre", { textContent: text }))
  return wrap
}

function toolElement(tool: AgentTool, key: string) {
  const done = tool.status === "completed"
  const failed = tool.status === "failed" || (tool.exitCode !== null && tool.exitCode !== 0)
  const output = tool.output.trimEnd()
  const input = tool.input?.trimEnd() ?? ""
  const ask = toolAsks.get(key)
  const box = element("details", { className: ask ? "tool asking" : "tool" })
  const summary = element("summary")
  const explaining = toolMode === "explain" && tool.explanation
  const lines = output ? output.split("\n").length : 0
  const chip = ask
    ? { className: "chip warn", textContent: "needs approval" }
    : { className: failed ? "chip bad" : done ? "chip ok" : "chip info", textContent: failed ? `exit ${tool.exitCode ?? "?"}` : done ? "✓" : tool.status }
  const note = [toolAnswers.get(key), lines ? `${lines} ${lines === 1 ? "line" : "lines"}` : ""].filter(Boolean).join(" · ")
  summary.append(
    element("span", chip),
    element("span", { className: explaining ? "tool-title explain" : "tool-title", textContent: explaining ? tool.explanation! : tool.title.split("\n")[0] }),
    element("span", { className: "meta", textContent: note })
  )
  box.append(summary)
  if (input) box.append(section(tool.kind === "execute" ? "Command" : "Input", input))
  if (output) box.append(section("Output", output))
  if (!input && !output) box.append(element("div", { className: "tool-section tool-label", textContent: "No input or output recorded." }))
  box.open = failed || openTools.has(key)
  box.addEventListener("toggle", () => (box.open ? openTools.add(key) : openTools.delete(key)))
  if (!ask) return box
  const item = element("div", { className: "tool-item" })
  const bar = askSection(ask)
  bar.classList.add("attached")
  item.append(box, bar)
  return item
}

function agentView(turn: number, prompt: string, cwd: string): AgentView {
  const existing = agentViews.get(turn)
  if (existing) return existing
  const article = element("article", { className: "block agent" })
  article.dataset.turn = String(turn)
  const header = document.createElement("header")
  const caret = element("span", { className: "caret", textContent: "▾" })
  const bh = element("div", { className: "bh" })
  const meta = element("span", { className: "meta", textContent: `${tilde(cwd, home)} · thinking…` })
  bh.append(element("span", { className: "prompt", textContent: prompt }), meta)
  const status = element("span", { className: "chip info", textContent: "Claude" })
  header.append(caret, element("span", { className: "ask", textContent: "@" }), bh, element("span", { className: "grow" }), status)
  header.addEventListener("click", () => toggleByHand(article))
  const body = element("div", { className: "agent-body block-body" })
  const asks = askArea()
  body.append(asks.root)
  article.append(header, body)
  blocksEl.append(article)
  const view: AgentView = { article, meta, status, body, asks, parts: [], tools: [] }
  applyAutoCollapse()
  agentViews.set(turn, view)
  return view
}

const expandedToolRuns = new Set<string>()

function toolRun(view: AgentView, indexes: number[], key: string) {
  const run = element("div", { className: "tool-run" })
  const rows = indexes.map((index) => toolElement(view.tools[index], `${view.article.dataset.turn}:${index}`))
  const earlier = rows.slice(0, -1)
  if (earlier.length) {
    const expanded = expandedToolRuns.has(key)
    const toggle = element("button", {
      className: "btn ghost sm asks-toggle",
      textContent: expanded ? "Hide earlier tool calls" : `Show ${earlier.length} earlier tool ${earlier.length === 1 ? "call" : "calls"}`,
    })
    toggle.addEventListener("click", () => {
      if (expandedToolRuns.has(key)) expandedToolRuns.delete(key)
      else expandedToolRuns.add(key)
      renderAgentBody(view)
    })
    run.append(toggle)
    if (expanded) run.append(...earlier)
  }
  run.append(...rows.slice(-1))
  return run
}

function renderAgentBody(view: AgentView) {
  const children: HTMLElement[] = []
  let pendingTools: number[] = []
  const flushTools = () => {
    if (!pendingTools.length) return
    children.push(toolRun(view, pendingTools, `${view.article.dataset.turn}:run${children.length}`))
    pendingTools = []
  }
  for (const part of view.parts) {
    if (part._tag === "tool") {
      if (view.tools[part.value]) pendingTools.push(part.value)
      continue
    }
    flushTools()
    if (part.value.trim()) children.push(renderMarkdown(part.value))
  }
  flushTools()
  view.body.replaceChildren(...children, view.asks.root)
}

function addText(view: AgentView, text: string) {
  const last = view.parts[view.parts.length - 1]
  if (last?._tag === "text") view.parts[view.parts.length - 1] = { _tag: "text", value: last.value + text }
  else view.parts.push({ _tag: "text", value: text })
}

function setTool(view: AgentView, index: number, tool: AgentTool) {
  if (!view.tools[index]) view.parts.push({ _tag: "tool", value: index })
  view.tools[index] = tool
}

function finishAgentTurn(turn: AgentTurnFinished) {
  const view = agentView(turn.turn, turn.prompt, turn.cwd)
  for (const key of [...toolAsks.keys()]) if (key.startsWith(`${turn.turn}:`)) toolAsks.delete(key)
  view.tools = [...turn.tools]
  view.parts = turn.parts ? [...turn.parts] : [...turn.tools.map((_, value): AgentPart => ({ _tag: "tool", value })), { _tag: "text", value: turn.text }]
  renderAgentBody(view)
  const failed = turn.stopReason.startsWith("error")
  view.status.className = failed ? "chip bad" : "chip ok"
  view.status.textContent = failed ? "error" : "✓"
  view.meta.textContent = `${tilde(turn.cwd, home)} · ${duration(turn.durationMs)}${failed ? ` · ${turn.stopReason}` : ""}`
  if (turn.contextNote) view.meta.append(element("span", { className: "context-note", textContent: ` · told Claude: ${turn.contextNote}` }))
  for (const box of [...view.asks.current.children]) retireAsk(view.asks, box)
  view.article.classList.add("done")
}

type PermissionOption = { optionId: string; name: string; kind: string }

function showPermission(message: { id: number; turn: number | null; title: string; details?: string | null; options: PermissionOption[] }, answer: (id: number, optionId: string) => void) {
  const view = message.turn !== null ? agentViews.get(message.turn) : undefined
  const asks = view?.asks ?? looseAsks
  if (!view && !looseAsks.root.isConnected) blocksEl.append(looseAsks.root)
  for (const earlier of [...asks.current.children]) retireAsk(asks, earlier)
  const box = element("div", { className: "permission" })
  box.dataset.permission = String(message.id)
  box.append(element("h3", { textContent: `Claude wants to: ${message.title}` }))
  if (message.details) {
    const details = element("details", { className: "permission-details" })
    details.append(element("summary", { textContent: "Show details" }))
    const content = element("div", { className: "markdown" })
    setMarkdown(content, message.details)
    details.append(content)
    details.addEventListener("toggle", () => ((details.firstChild as HTMLElement).textContent = details.open ? "Hide details" : "Show details"))
    box.append(details)
  }
  const options = element("div", { className: "opts" })
  for (const option of message.options) {
    const button = element("button", { className: `opt ${option.kind.startsWith("allow") ? "allow" : "reject"}` })
    button.dataset.option = option.optionId
    button.append(element("b", { textContent: option.name }))
    button.addEventListener("click", () => answer(message.id, option.optionId))
    options.append(button)
  }
  box.append(options)
  asks.current.append(box)
  return box
}

const docPanel = $<HTMLElement>("doc")
const docTitle = $<HTMLSpanElement>("doc-title")
const docPath = $<HTMLSpanElement>("doc-path")
const docBody = $<HTMLElement>("doc-body")
let docShownPath = ""
let resizeTerminal = () => {}

function setDocVisible(visible: boolean) {
  if (docPanel.hidden === !visible) return
  docPanel.hidden = !visible
  requestAnimationFrame(() => resizeTerminal())
}

function openDoc(path: string) {
  docTitle.textContent = path.split("/").pop() ?? path
  docPath.textContent = tilde(path, home)
  if (path !== docShownPath) docBody.textContent = "Loading…"
  setDocVisible(true)
}

function showDocContent(path: string, markdown: string) {
  const reload = path === docShownPath
  const scrollable = docBody.scrollHeight - docBody.clientHeight
  const ratio = reload && scrollable > 0 ? docBody.scrollTop / scrollable : 0
  openDoc(path)
  docShownPath = path
  setMarkdown(docBody, markdown)
  docBody.scrollTop = ratio * (docBody.scrollHeight - docBody.clientHeight)
  if (reload) {
    docBody.classList.remove("flash")
    void docBody.offsetWidth
    docBody.classList.add("flash")
  }
}

docBody.addEventListener("click", (event) => {
  const link = (event.target as HTMLElement).closest("a")
  if (!link) return
  event.preventDefault()
  window.mozaic.openExternal(link.href)
})

const clock = (ms: number | bigint) => new Date(Number(ms)).toLocaleTimeString([], { hour: "numeric", minute: "2-digit", second: "2-digit" })

function startNewSession(at: number | bigint) {
  blocksEl.replaceChildren(element("div", { className: "divider", textContent: `New session · ${clock(at)}` }))
  agentViews.clear()
  runningChip.hidden = true
}

function applyEvent(event: Event) {
  switch (event._tag) {
    case "sessionStarted":
      addDivider(event)
      break
    case "cwdChanged":
      setCwd(event.value)
      break
    case "blockStarted":
      runningChip.hidden = false
      runningChip.textContent = `running · ${event.command}`
      runningChip.dataset.block = String(event.block)
      break
    case "blockFinished":
      if (runningChip.dataset.block === String(event.block)) runningChip.hidden = true
      addBlock(event)
      break
    case "agentTurnStarted":
      agentView(event.turn, event.prompt, event.cwd)
      break
    case "agentTurnFinished":
      finishAgentTurn(event)
      break
    case "docOpened":
      openDoc(event.value)
      break
    case "docClosed":
      docShownPath = ""
      setDocVisible(false)
      break
    case "streamCleared":
      startNewSession(event.value)
      break
  }
}

function applySnapshot(state: StreamState) {
  blocksEl.replaceChildren()
  for (const item of state.items) {
    if (item._tag === "block") addBlock(item)
    else if (item._tag === "agentTurn") finishAgentTurn(item)
    else if (item._tag === "newSession") blocksEl.append(element("div", { className: "divider", textContent: `New session · ${clock(item.value)}` }))
    else addDivider(item)
  }
  setCwd(state.cwd)
  applyAutoCollapse()
  if (state.doc !== null) openDoc(state.doc)
  else setDocVisible(false)
}

const phase = new URLSearchParams(location.search).get("scenario")
const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))
const nextPaint = () => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())))

let snapshotItems = -1

function connect() {
  const port = new URLSearchParams(location.search).get("port") ?? "7777"
  const ws = new WebSocket(`ws://127.0.0.1:${port}`)
  ws.binaryType = "arraybuffer"
  const send = (message: object) => ws.send(JSON.stringify(message))
  const key = (name: string, mods: Partial<{ ctrl: boolean; alt: boolean; shift: boolean }> = {}) =>
    send({ type: "key", key: name, ctrl: false, alt: false, shift: false, ...mods })

  ws.onopen = () => {
    send({ type: "hello", ...terminalSize() })
    if (phase) runScenario(phase, key)
  }
  ws.onerror = () => setTimeout(connect, 200)
  ws.onmessage = (message) => {
    if (typeof message.data !== "string") {
      applyFrame(message.data)
      return
    }
    const data = JSON.parse(message.data)
    switch (data.type) {
      case "snapshot": {
        const state = decodeState(data.state)
        snapshotItems = state.items.length
        applySnapshot(state)
        break
      }
      case "event":
        applyEvent(decodeEvent(data.event))
        break
      case "agentLive": {
        const view = agentView(data.turn, data.prompt, data.cwd)
        view.parts = data.parts
        view.tools = data.tools
        renderAgentBody(view)
        break
      }
      case "agentText": {
        const view = agentViews.get(data.turn)
        if (view) {
          addText(view, data.text)
          renderAgentBody(view)
        }
        break
      }
      case "agentTool": {
        const view = agentViews.get(data.turn)
        if (view) {
          setTool(view, data.index, data.tool)
          renderAgentBody(view)
        }
        break
      }
      case "permission": {
        const view = data.turn !== null ? agentViews.get(data.turn) : undefined
        if (view && data.toolIndex !== null && view.tools[data.toolIndex]) {
          const key = `${data.turn}:${data.toolIndex}`
          toolAsks.set(key, data)
          askKeys.set(data.id, key)
          renderAgentBody(view)
        } else {
          showPermission(data, (id, optionId) => send({ type: "permission", id, optionId }))
        }
        console.log(`waiting for your approval: ${data.title}`)
        window.mozaic.notify("Claude needs your approval", data.title)
        break
      }
      case "doc":
        showDocContent(data.path, data.markdown)
        break
      case "permissionResolved": {
        const key = askKeys.get(data.id)
        if (key) {
          const ask = toolAsks.get(key)
          const chosen = ask?.options.find((option) => option.optionId === data.optionId)
          toolAnswers.set(key, chosen?.kind.startsWith("allow") ? "Allowed" : "Rejected")
          toolAsks.delete(key)
          askKeys.delete(data.id)
          const view = agentViews.get(Number(key.split(":")[0]))
          if (view) renderAgentBody(view)
          break
        }
      }
        document.querySelectorAll(`[data-permission="${data.id}"]`).forEach((box) => {
          box.classList.add("resolved")
          const picked = box.querySelector(`button[data-option="${CSS.escape(data.optionId)}"]`)
          const allowed = picked?.classList.contains("allow") ?? false
          const chosen = picked?.querySelector("b")?.textContent ?? data.optionId
          box.querySelector(".opts")?.remove()
          const answered = element("div", { className: "answered" })
          answered.append(element("span", { className: allowed ? "chip ok" : "chip bad", textContent: allowed ? "✓" : "✕" }), document.createTextNode(chosen))
          box.append(answered)
          const asks = [...agentViews.values()].map((view) => view.asks).find((a) => a.current.contains(box)) ?? looseAsks
          if (asks.current.contains(box)) retireAsk(asks, box)
        })
        break
      case "live":
        liveState = { top: data.top, fullscreen: data.fullscreen }
        live.classList.toggle("fullscreen", liveState.fullscreen)
        needsFullDraw = true
        break
    }
  }
  resizeTerminal = () => send({ type: "resize", ...terminalSize() })
  answerPermission = (id, optionId) => send({ type: "permission", id, optionId })
  const settingsPanel = $<HTMLElement>("settings-panel")
  const keepOpenInput = $<HTMLInputElement>("keep-open")
  keepOpenInput.value = String(keepOpen)
  $<HTMLButtonElement>("settings").addEventListener("click", () => (settingsPanel.hidden = !settingsPanel.hidden))
  const toolModeSelect = $<HTMLSelectElement>("tool-mode")
  toolModeSelect.value = toolMode
  toolModeSelect.addEventListener("change", () => {
    toolMode = toolModeSelect.value === "raw" ? "raw" : "explain"
    try {
      localStorage.setItem(toolModeKey, toolMode)
    } catch {}
    for (const view of agentViews.values()) renderAgentBody(view)
  })
  keepOpenInput.addEventListener("input", () => {
    const value = Number(keepOpenInput.value)
    if (!Number.isInteger(value) || value < 0) return
    keepOpen = value
    try {
      localStorage.setItem(keepOpenKey, String(value))
    } catch {}
    applyAutoCollapse()
  })
  const themeButton = $<HTMLButtonElement>("theme")
  themeButton.textContent = theme === "dark" ? "☀" : "☾"
  themeButton.title = theme === "dark" ? "Switch to light (Latte)" : "Switch to dark (Frappé)"
  themeButton.addEventListener("click", () => {
    try {
      localStorage.setItem("mozaic-theme", theme === "dark" ? "light" : "dark")
    } catch {}
    location.reload()
  })
  addEventListener("resize", resizeTerminal)
  $<HTMLButtonElement>("doc-close").addEventListener("click", () => send({ type: "closeDoc" }))
  addEventListener("keydown", (event) => {
    if (event.metaKey || ["Shift", "Control", "Alt", "Meta", "CapsLock"].includes(event.key)) return
    if ((event.target as HTMLElement).closest("button, input, select, textarea")) return
    event.preventDefault()
    key(event.key, { ctrl: event.ctrlKey, alt: event.altKey, shift: event.shiftKey })
  })
  addEventListener("paste", (event) => {
    const text = event.clipboardData?.getData("text/plain")
    if (text) send({ type: "paste", text })
    event.preventDefault()
  })
}

async function runScenario(name: string, key: (name: string, mods?: object) => void) {
  const type = async (text: string) => {
    for (const char of text) key(char)
    key("Enter")
    await pause(1500)
  }
  const snap = async (label: string) => {
    await nextPaint()
    await window.mozaic.snap(`${name}-${label}`)
  }
  await pause(2500)
  console.log(`scenario ${name}: snapshot had ${snapshotItems} items`)
  if (name === "a") {
    await type("echo first window")
    await type("ls -la / | head -5")
    await type("false")
    await snap("before-close")
  } else if (name === "b") {
    await snap("reattached")
    await type("echo after reattach")
    await snap("after-command")
  } else if (name === "pipe") {
    const deadline = Date.now() + 120_000
    await type("ls -G / | @ how many of these entries start with a capital letter? answer with just the number")
    while (!document.querySelector(".block.agent.done") && Date.now() < deadline) await pause(250)
    const block = [...document.querySelectorAll(".block:not(.agent)")].pop()
    console.log(`pipe block: ${block?.querySelector(".cmd")?.textContent} | ${block?.querySelector(".chip")?.textContent} | ${block?.querySelector(".output")?.textContent?.trim()}`)
    console.log(`pipe colored spans in block: ${[...(block?.querySelectorAll(".output span") ?? [])].filter((span) => (span as HTMLElement).style.color).length}`)
    console.log(`pipe note: ${document.querySelector(".block.agent .context-note")?.textContent}`)
    console.log(`pipe answer: ${document.querySelector(".block.agent.done .agent-text")?.textContent?.trim()}`)
    await snap("result")
  } else if (name === "clear") {
    const finished = () => document.querySelectorAll(".block.agent.done").length
    const waitForTurns = async (count: number) => {
      const deadline = Date.now() + 120_000
      while (finished() < count && Date.now() < deadline) await pause(250)
    }
    await type("echo before")
    await type("@ remember the word pineapple. reply with just: ok")
    await waitForTurns(1)
    await snap("before-clear")
    await type("clear")
    await pause(800)
    console.log(`blocks after clear: ${blocksEl.querySelectorAll(".block").length}, divider: ${blocksEl.querySelector(".divider")?.textContent}`)
    await type("echo after")
    await type("@ what word did I ask you to remember? if you don't know, reply with just: no word")
    await waitForTurns(1)
    await snap("after-clear")
    console.log(`answer after clear: ${document.querySelector(".block.agent.done .agent-text")?.textContent?.trim()}`)
  } else if (name === "doc") {
    const docText = () => docPanel.hidden ? "(panel hidden)" : docBody.textContent ?? ""
    await type("printf '# Scenario doc\\n\\nFirst version.\\n' > ~/scenario-doc.md")
    await type("mz open ~/scenario-doc.md")
    await snap("open")
    console.log(`doc after open: ${docText().slice(0, 60)}`)
    await type("printf '\\n## Added live\\n\\n| step | status |\\n|---|---|\\n| open | done |\\n| reload | done |\\n\\n- one\\n- two\\n' >> ~/scenario-doc.md")
    await snap("reloaded")
    console.log(`doc after append contains "Added live": ${docText().includes("Added live")}`)
    await type("mz open ~/source/mozaic/docs/spike-m2.md")
    await snap("real-doc")
    console.log(`real doc title: ${docTitle.textContent}`)
  } else if (name === "doc-reattach") {
    console.log(`doc panel after reattach: ${docPanel.hidden ? "hidden" : docTitle.textContent}`)
    await snap("restored")
    $<HTMLButtonElement>("doc-close").click()
    await pause(800)
    console.log(`doc panel after close: ${docPanel.hidden ? "hidden" : "visible"}`)
    await snap("closed")
  } else if (name === "agent") {
    const finished = () => document.querySelectorAll(".block.agent.done").length
    const waitForTurns = async (count: number) => {
      const deadline = Date.now() + 120_000
      while (finished() < count && Date.now() < deadline) await pause(250)
    }
    await type("@ what is 2+2? answer in five words or fewer")
    await waitForTurns(1)
    await snap("one-turn")
    await type("cd /tmp")
    await type("@ use the bash tool to run: touch mozaic-agent-probe.txt && ls mozaic-agent-probe.txt — then reply with one short sentence")
    await waitForTurns(2)
    await snap("tool-and-permission")
  } else {
    await snap("after-daemon-restart")
    await type("echo new shell")
    await snap("new-shell")
  }
  window.mozaic.quit()
}

connect()

export {}
