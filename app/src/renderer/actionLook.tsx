import type { Action } from "../generated/mozaic_ui.ts"
import { hasIcon, NamedIcon } from "./icons.tsx"
import type { Emphasis } from "./kit/Button.tsx"

export const lookOf = (action: Action, emphasis: Emphasis) => ({
  emphasis: action.emphasis ?? emphasis,
  "data-tip": action.hint ?? undefined,
  icon: action.icon != null && hasIcon(action.icon) ? <NamedIcon name={action.icon} title={action.label} /> : undefined,
})
