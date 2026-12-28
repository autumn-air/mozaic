import type { Action, TypedCell } from "../generated/mozaic_ui.ts"
import { Badge } from "./kit/Badge.tsx"

type Props = { cell: TypedCell; onAct: (action: Action) => unknown }

export function CellContent({ cell, onAct }: Props) {
  const { kind, text, tone, request } = cell
  if (kind === "badge") return <Badge text={text} tone={tone} />
  if (kind === "code") return <code className="kit-cell-code">{text}</code>
  if (kind === "link" && request !== null)
    return (
      <button type="button" className="kit-cell-link" onClick={() => onAct(request)}>
        {text}
      </button>
    )
  if (tone === null) return text
  return <span data-tone={tone}>{text}</span>
}
