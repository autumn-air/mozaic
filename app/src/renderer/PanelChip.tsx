import { RegistryContext, useAtomValue } from "@effect/atom-react"
import { useContext } from "react"
import { aboutAtom, listed, openedAtom, revealAllAtom, revealAtom, workspacesAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { heldElsewhere } from "./grouping.ts"
import { useHeld } from "./held.ts"
import { openWorkspace } from "./panels.ts"
import { panelTitle, TypeTag } from "./panelTypes.tsx"

type Props = {
  connection: Connection
  panel: string
  workspace?: string | null
  onProblem: (problem: string) => void
}

export const useCurrentWorkspace = () => {
  const opened = useHeld(useAtomValue(openedAtom))
  return opened && "value" in opened ? opened.value : null
}

export const useShowPanel = (connection: Connection, onProblem: (problem: string) => void) => {
  const registry = useContext(RegistryContext)
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const current = useCurrentWorkspace()
  return (panel: string, workspace: string | null = null) => {
    const reveal = () => registry.set(revealAtom, { panel, tab: false })
    const elsewhere = heldElsewhere(workspaces, current, panel, workspace)
    if (!elsewhere) return reveal()
    openWorkspace(connection, elsewhere.workspace).then(reveal, (error: unknown) => onProblem(String(error)))
  }
}

export const useShowPanels = (connection: Connection, onProblem: (problem: string) => void) => {
  const registry = useContext(RegistryContext)
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const opened = useHeld(useAtomValue(openedAtom))
  const current = opened && "value" in opened ? opened.value : null
  return (panels: readonly string[], canvas: boolean) => {
    const first = panels[0]
    if (first === undefined) return
    const reveal = () => registry.set(revealAllAtom, { panels, canvas })
    const elsewhere = heldElsewhere(workspaces, current, first)
    if (!elsewhere) return reveal()
    openWorkspace(connection, elsewhere.workspace).then(reveal, (error: unknown) => onProblem(String(error)))
  }
}

export function PanelChip({ connection, panel, workspace = null, onProblem }: Props) {
  const abouts = useAtomValue(aboutAtom)
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const showPanel = useShowPanel(connection, onProblem)
  const kind = workspaces.flatMap(({ panels }) => panels).find((held) => held.panel === panel)?.kind
  if (kind === undefined) return null

  const show = () => showPanel(panel, workspace)

  return (
    <button
      type="button"
      className="panel-chip"
      aria-label={`Go to ${panelTitle(kind, abouts.get(panel))}`}
      onClick={show}
    >
      <TypeTag kind={kind} /> {panelTitle(kind, abouts.get(panel))}
    </button>
  )
}
