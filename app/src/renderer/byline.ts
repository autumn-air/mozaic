import type { BylinePart } from "../generated/mozaic_ui.ts"

const said = (part: BylinePart) => (part._tag === "badge" ? part.text : part.value)

export const keyed = (parts: readonly BylinePart[]) => {
  const seen = new Map<string, number>()
  return parts.map((part) => {
    const base = `${part._tag}:${said(part)}`
    const count = seen.get(base) ?? 0
    seen.set(base, count + 1)
    return { key: `${base}:${count}`, part }
  })
}
