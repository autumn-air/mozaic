import type { EmptyState } from "../generated/mozaic_ui.ts"
import { NamedIcon } from "./icons.tsx"
import { type Acting, buttons } from "./KitPage.tsx"

export function EmptyView({
  empty,
  pending,
  onAct,
  className,
}: Partial<Acting> & { empty: EmptyState; className?: string }) {
  const { icon, title, detail, action } = empty
  return (
    <div className={className === undefined ? "kit-empty" : `kit-empty ${className}`}>
      {icon !== null && (
        <span className="kit-empty-icon" aria-hidden="true">
          <NamedIcon name={icon} title={title} />
        </span>
      )}
      <b>{title}</b>
      {detail !== null && <span className="kit-empty-detail">{detail}</span>}
      {action !== null && onAct !== undefined && buttons(null, [action], { pending, onAct })}
    </div>
  )
}
