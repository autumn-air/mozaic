import type { Checklist } from "../generated/mozaic_ui.ts"
import { Badge } from "./kit/Badge.tsx"
import { RunMark } from "./RunMark.tsx"
import { CHECK_STATES } from "./section.ts"

export function ChecklistView({ checklist }: { checklist: Checklist }) {
  const numbered = checklist.numbered === true
  const List = numbered ? "ol" : "ul"
  return (
    <List className="kit-checklist" data-numbered={numbered || undefined}>
      {checklist.checks.map(({ tone, label, detail, chips }, at) => (
        <li key={label} className={`kit-check ${tone}`} data-chips={chips.length > 0 || undefined}>
          {numbered && <span className="kit-check-number">{at + 1}</span>}
          <RunMark state={CHECK_STATES[tone]} said />
          <span className="kit-check-label">{label}</span>
          {chips.length > 0 && (
            <span className="kit-check-chips">
              {chips.map((chip) => (
                <Badge key={chip} text={chip} />
              ))}
            </span>
          )}
          {detail !== null && <span className="kit-check-detail">{detail}</span>}
        </li>
      ))}
    </List>
  )
}
