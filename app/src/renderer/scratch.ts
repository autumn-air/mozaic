import type { Sheet } from "../generated/mozaic_ui.ts"

export const ASK_AND_RUN = "mozaic:ask-and-run"

const sheetOf = (title: string, request: string, payload: object, input: Sheet["input"]): Sheet => ({
  title,
  request,
  payload: JSON.stringify(payload),
  panel: "mozaic:terminal",
  keep: "keep-scratch",
  dismiss: "dismiss-scratch",
  input,
})

export const askSheet = (text: string, cwd: string): Sheet =>
  sheetOf("Your agent", "ask", { text, cwd }, { _tag: "field", prefix: "@", text: "" })

export const runSheet = (command: string, cwd: string): Sheet => sheetOf("Shell", "run", { command, cwd }, null)

export const quoted = (text: string) => `'${text.replaceAll("'", "'\\''")}'`

export const ranAs = (command: string, text: string) => `${command} ${quoted(text)}`

export const noted = (text: string, at: Date) => {
  const day = at.toLocaleDateString([], { year: "numeric", month: "short", day: "numeric" })
  const time = at.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })
  return `\n## ${day}, ${time}\n\n${text.trim()}\n`
}

type Held = { readonly panel: string; readonly kind: string }

type Shown =
  | { readonly stage: "sheet"; readonly panel: string | null; readonly sheet: { readonly panel: string } }
  | { readonly stage: "picking" | "note" }
  | null

export const heldWithSheet = (held: readonly Held[], scratch: Shown): readonly Held[] =>
  scratch?.stage === "sheet" && scratch.panel !== null
    ? [...held, { panel: scratch.panel, kind: scratch.sheet.panel }]
    : held
