import { useAtomValue } from "@effect/atom-react"
import type { Action, MadeBar } from "../generated/mozaic_ui.ts"
import { lookOf } from "./actionLook.tsx"
import { aboutAtom, listed, workspacesAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { useHeld } from "./held.ts"
import { NamedIcon } from "./icons.tsx"
import { Button } from "./kit/Button.tsx"
import { tip } from "./kit/tip.ts"
import { useShowPanel } from "./PanelChip.tsx"
import { panelTitle } from "./panelTypes.tsx"

type Props = {
  connection: Connection
  made: MadeBar
  pending: string | undefined
  onAct: (action: Action) => Promise<boolean>
  onProblem: (problem: string) => void
}

export const PROTOTYPE_LABEL = "Prototype"

export const makerSaid = (title: string) => `Claude in ${title}`

function Source({ connection, made, onProblem }: Pick<Props, "connection" | "made" | "onProblem">) {
  const abouts = useAtomValue(aboutAtom)
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const showPanel = useShowPanel(connection, onProblem)
  const { maker } = made
  const kind = workspaces.flatMap(({ panels }) => panels).find((held) => held.panel === maker)?.kind
  if (maker !== null && kind !== undefined) {
    const said = makerSaid(panelTitle(kind, abouts.get(maker)))
    return (
      <button
        type="button"
        className="sk-maker"
        {...tip(`Made by ${said}. Click to bring that terminal forward.`)}
        onClick={() => showPanel(maker)}
      >
        <NamedIcon name="claude" title="Claude" />
        <span>{said}</span>
      </button>
    )
  }
  if (made.label === null) return null
  const marked = made.label.startsWith(PROTOTYPE_LABEL)
  return (
    <span className="sk-source">
      {!marked && <NamedIcon name={made.tinted ? "claude" : "folder"} title={made.label} />}
      {made.label}
    </span>
  )
}

export function MadeBarView({ connection, made, pending, onAct, onProblem }: Props) {
  return (
    <div className={made.tinted ? "sk-bar" : "sk-bar plain"}>
      <Source made={made} connection={connection} onProblem={onProblem} />
      {made.live && (
        <span className="sk-live" {...tip("Live: it draws again each time its file is saved")}>
          <span key={made.revision ?? ""} className="dot ok" aria-hidden="true" />
          Live
        </span>
      )}
      <span className="grow" />
      {made.actions.map((action) => (
        <Button
          key={action.label}
          {...lookOf(action, "secondary")}
          size="small"
          className="sk-action"
          disabled={pending === action.label}
          onClick={() => void onAct(action)}
        >
          {action.label}
        </Button>
      ))}
    </div>
  )
}
