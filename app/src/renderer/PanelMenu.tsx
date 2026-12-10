import type { Group } from "../generated/mozaic_workspace.ts"
import type { DockingSide } from "./apps.ts"
import { MenuChoices, RightClickBox } from "./ChoiceMenu.tsx"
import type { Point } from "./canvas.ts"
import type { Connection } from "./connection.ts"
import { usePanelChoices } from "./described.ts"
import { dockChoice } from "./dockMenu.ts"
import { MenuItem, MenuSeparator } from "./kit/Menu.tsx"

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
    <RightClickBox label="Panel actions" placed={{ at }} offered={choices} onClose={onClose}>
      <MenuItem label="Open as a tab" onClick={onOpenTab} />
      <MenuItem label="Rename…" onClick={onRename} />
      {named && <MenuItem label="Use its own name" onClick={onForget} />}
      {!onRemove && <MenuItem label={collapsed ? "Expand" : "Collapse"} onClick={onToggle} />}
      {group && <MenuItem label={`Unlink from ${group.name}`} onClick={onUnlink} />}
      {onRemove ? (
        <MenuItem label="Remove from the canvas" onClick={onRemove} />
      ) : (
        <MenuChoices choices={[dockChoice(onDock)]} onChosen={onClose} />
      )}
      {choices.length > 0 && <MenuSeparator />}
      <MenuChoices choices={choices} onChosen={onClose} />
    </RightClickBox>
  )
}
