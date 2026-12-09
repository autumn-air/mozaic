import type { Group } from "../generated/mozaic_workspace.ts"
import type { DockingSide } from "./apps.ts"
import { MenuChoices, RightClickBox } from "./ChoiceMenu.tsx"
import type { Point } from "./canvas.ts"
import type { Connection } from "./connection.ts"
import { usePanelChoices } from "./described.ts"
import { dockChoice } from "./dockMenu.ts"

type Props = {
  connection: Connection
  panel: string
  kind: string
  at: Point
  group: Group | undefined
  collapsed: boolean
  onOpenTab: () => void
  onToggle: () => void
  named: boolean
  onRename: () => void
  onForget: () => void
  onUnlink: () => void
  onDock: (side: DockingSide) => void
  onRemove?: (() => void) | undefined
  onClose: () => void
}

export function PanelMenu({
  connection,
  panel,
  kind,
  at,
  group,
  collapsed,
  named,
  onOpenTab,
  onToggle,
  onRename,
  onForget,
  onUnlink,
  onDock,
  onRemove,
  onClose,
}: Props) {
  const choices = usePanelChoices(connection, panel, kind)
  return (
    <RightClickBox
      label="Panel actions"
      className="option-menu canvas-menu floating-menu"
      placed={{ at }}
      offered={choices}
      onClose={onClose}
    >
      <button type="button" role="menuitem" className="option-choice" onClick={onOpenTab}>
        <span className="option-name">Open as a tab</span>
      </button>
      <button type="button" role="menuitem" className="option-choice" onClick={onRename}>
        <span className="option-name">Rename…</span>
      </button>
      {named && (
        <button type="button" role="menuitem" className="option-choice" onClick={onForget}>
          <span className="option-name">Use its own name</span>
        </button>
      )}
      {!onRemove && (
        <button type="button" role="menuitem" className="option-choice" onClick={onToggle}>
          <span className="option-name">{collapsed ? "Expand" : "Collapse"}</span>
        </button>
      )}
      {group && (
        <button type="button" role="menuitem" className="option-choice" onClick={onUnlink}>
          <span className="option-name">Unlink from {group.name}</span>
        </button>
      )}
      {onRemove ? (
        <button type="button" role="menuitem" className="option-choice" onClick={onRemove}>
          <span className="option-name">Remove from the canvas</span>
        </button>
      ) : (
        <MenuChoices choices={[dockChoice(onDock)]} onChosen={onClose} />
      )}
      {choices.length > 0 && <hr className="text-menu-line" />}
      <MenuChoices choices={choices} onChosen={onClose} />
    </RightClickBox>
  )
}
