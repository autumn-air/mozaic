import type { CSSProperties } from "react"
import { fileName } from "./files.ts"
import { tip } from "./kit/tip.ts"

type Shape = "atom" | "file" | "git" | "image" | "lock" | "markdown" | "toml"

type Look = { readonly color: string } & ({ readonly text: string } | { readonly shape: Shape })

const SHAPES: Readonly<Record<Exclude<Shape, "atom">, string>> = {
  file: "M9 1.5H4a1 1 0 0 0-1 1v11a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1V5.5zM9 1.5v4h4",
  git: "M8 1.5 14.5 8 8 14.5 1.5 8zM6 5l2 2v4M8 7l2 2",
  image: "M2 3h12v10H2zM2 11l3.5-3.5 3 3 2-2L14 12M10.5 5.5h.01",
  lock: "M4 7.5h8v6H4zM5.5 7.5V5a2.5 2.5 0 0 1 5 0v2.5",
  markdown: "M1.5 4h13v8h-13zM4 10V6l1.75 2L7.5 6v4M11 6v4M9.5 8.5 11 10l1.5-1.5",
  toml: "M3 4h10M3 8h10M3 12h10M5.5 2.5v3M10.5 6.5v3M7 10.5v3",
}

const FOLDER = "M2 4.5h4l1.5 1.5H14v6.5H2z"

const FOLDER_OPEN = "M2 12.5v-8h4l1.5 1.5H13v1.5M2 12.5l2-5h10.5l-2 5z"

const LINK = "M6.5 9.5l3-3M7 4.5l1-1a2.5 2.5 0 0 1 3.5 3.5l-1 1M9 11.5l-1 1A2.5 2.5 0 0 1 4.5 9l1-1"

const lettered = (text: string, color: string): Look => ({ text, color })

const drawn = (shape: Shape, color: string): Look => ({ shape, color })

const BY_NAME: Readonly<Record<string, Look>> = {
  ".gitignore": drawn("git", "orange"),
  ".gitattributes": drawn("git", "orange"),
  "Cargo.lock": drawn("lock", "faint"),
  "bun.lock": drawn("lock", "faint"),
  "package-lock.json": drawn("lock", "faint"),
  "package.json": lettered("{}", "green"),
  "Cargo.toml": drawn("toml", "orange"),
  "mozaic.toml": drawn("toml", "accent"),
}

const BY_TYPE: Readonly<Record<string, Look>> = {
  ts: lettered("TS", "blue"),
  mts: lettered("TS", "blue"),
  js: lettered("JS", "yellow"),
  mjs: lettered("JS", "yellow"),
  cjs: lettered("JS", "yellow"),
  tsx: drawn("atom", "cyan"),
  jsx: drawn("atom", "cyan"),
  rs: lettered("RS", "orange"),
  py: lettered("PY", "blue"),
  go: lettered("GO", "cyan"),
  swift: lettered("SW", "orange"),
  json: lettered("{}", "yellow"),
  css: lettered("#", "purple"),
  html: lettered("<>", "orange"),
  xml: lettered("<>", "muted"),
  plist: lettered("<>", "muted"),
  wit: lettered("WIT", "teal"),
  yml: lettered("YML", "pink"),
  yaml: lettered("YML", "pink"),
  sh: lettered(">_", "green"),
  zsh: lettered(">_", "green"),
  toml: drawn("toml", "muted"),
  md: drawn("markdown", "blue"),
  markdown: drawn("markdown", "blue"),
  png: drawn("image", "pink"),
  jpg: drawn("image", "pink"),
  jpeg: drawn("image", "pink"),
  gif: drawn("image", "pink"),
  webp: drawn("image", "pink"),
  svg: drawn("image", "yellow"),
  ico: drawn("image", "pink"),
  wasm: lettered("WA", "purple"),
  pdf: lettered("PDF", "red"),
  lock: drawn("lock", "faint"),
  csv: lettered("CSV", "green"),
  tsv: lettered("TSV", "green"),
}

const PLAIN = drawn("file", "faint")

export const typeOf = (name: string) => {
  const bare = name.replace(/^\./, "")
  const dot = bare.lastIndexOf(".")
  return dot < 0 ? "" : bare.slice(dot + 1).toLowerCase()
}

export const lookOf = (name: string): Look => BY_NAME[name] ?? BY_TYPE[typeOf(name)] ?? PLAIN

function Atom() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <ellipse cx="8" cy="8" rx="6.5" ry="2.6" />
      <ellipse cx="8" cy="8" rx="6.5" ry="2.6" transform="rotate(60 8 8)" />
      <ellipse cx="8" cy="8" rx="6.5" ry="2.6" transform="rotate(120 8 8)" />
      <circle cx="8" cy="8" r="1" fill="currentColor" />
    </svg>
  )
}

export function Glyph({ d }: { d: string }) {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path d={d} />
    </svg>
  )
}

export function FileIcon({ name }: { name: string }) {
  const look = lookOf(name)
  const style = { "--ft": `var(--${look.color})` } as CSSProperties
  if ("text" in look)
    return (
      <span className={look.text.length > 2 ? "ft wide" : "ft"} style={style} aria-hidden="true">
        {look.text}
      </span>
    )
  return (
    <span className="ft" style={style} aria-hidden="true">
      {look.shape === "atom" ? <Atom /> : <Glyph d={SHAPES[look.shape]} />}
    </span>
  )
}

export function FolderIcon({ open }: { open: boolean }) {
  return (
    <span className="ft dir" aria-hidden="true">
      <Glyph d={open ? FOLDER_OPEN : FOLDER} />
    </span>
  )
}

export function PathIcon({ path }: { path: string }) {
  return path.endsWith("/") ? <FolderIcon open={false} /> : <FileIcon name={fileName(path)} />
}

export function LinkMark() {
  return (
    <span className="ft link-mark" {...tip("A link")} role="img" aria-label="A link">
      <Glyph d={LINK} />
    </span>
  )
}
