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
