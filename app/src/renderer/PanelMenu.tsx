import type { Group } from "../generated/mozaic_workspace.ts"
import type { DockingSide } from "./apps.ts"
import { MenuChoices, RightClickBox } from "./ChoiceMenu.tsx"
import type { Point, Rect } from "./canvas.ts"
import type { Connection } from "./connection.ts"
import { usePanelChoices } from "./described.ts"
import type { DiagramElement } from "./diagramElement.ts"
import { NEW_SHAPE } from "./diagramNew.ts"
import { dockChoice } from "./dockMenu.ts"
import { MenuItem, MenuSeparator } from "./kit/Menu.tsx"
import { KeepMenuItem } from "./panelTypes.tsx"
import { type QuickSize, sizeChoice, textChoice } from "./sizeMenu.ts"

type Props = {
  connection: Connection
  panel: string
  kind: string
  element?: DiagramElement | undefined
  rect: Rect | undefined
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
  onQuickSize: (quick: QuickSize) => void
  onUseSize: () => void
  scale: number
  kindText: number
  onUseText: (percent: number) => void
  onRemove?: (() => void) | undefined
  onNewShape?: (() => void) | undefined
  onClose: () => void
}

export function PanelMenu({
  connection,
  panel,
  kind,
  element,
  rect,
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
  onQuickSize,
  onUseSize,
  scale,
  kindText,
  onUseText,
  onRemove,
  onNewShape,
  onClose,
}: Props) {
  const choices = usePanelChoices(connection, panel, kind, element)
  return (
    <RightClickBox label="Panel actions" placed={{ at }} offered={choices} onClose={onClose}>
      {onNewShape && <MenuItem label={NEW_SHAPE} onClick={onNewShape} />}
      <KeepMenuItem panel={panel} onChosen={onClose} />
      <MenuItem label="Open as a tab" onClick={onOpenTab} />
      <MenuItem label="Rename…" onClick={onRename} />
      {named && <MenuItem label="Use its own name" onClick={onForget} />}
      {!onRemove && <MenuItem label={collapsed ? "Expand" : "Collapse"} onClick={onToggle} />}
      {group && <MenuItem label={`Unlink from ${group.name}`} onClick={onUnlink} />}
      <MenuChoices
        choices={[sizeChoice(kind, rect, onQuickSize, onUseSize), textChoice(kind, scale, kindText, onUseText)].flatMap(
          (choice) => (choice ? [choice] : []),
        )}
        onChosen={onClose}
      />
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
