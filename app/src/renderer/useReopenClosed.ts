import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useEffect, useRef } from "react"
import type { Workspace } from "../generated/mozaic_workspace.ts"
import {
  aboutAtom,
  closedPanelsAtom,
  dockedPanelsAtom,
  offeredPanelsAtom,
  panelNoteAtom,
  reopeningAtom,
} from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { useHeld } from "./held.ts"
import { openWorkspace } from "./panels.ts"
import { comesBack, NOTHING_TO_REOPEN, toReopen } from "./reopening.ts"

export const useReopenClosed = (
  connection: Connection,
  workspaces: readonly Workspace[],
  current: string | null,
  onFailed: (error: unknown) => void,
) => {
  const held = useHeld(useAtomValue(closedPanelsAtom))
  const offered = useAtomValue(offeredPanelsAtom)
  const abouts = useAtomValue(aboutAtom)
  const docked = useAtomValue(dockedPanelsAtom)
  const say = useAtomSet(panelNoteAtom)
  const bringBack = useAtomSet(reopeningAtom)
  const onTheWay = useRef(new Set<string>())
  const open = [...workspaces.flatMap(({ panels }) => panels), ...docked].map(({ panel, kind }) => ({
    panel,
    kind,
    key: abouts.get(panel)?.key ?? null,
  }))
  const openKey = open.map(({ panel }) => panel).join(" ")

  useEffect(() => {
    for (const panel of openKey.split(" ")) onTheWay.current.delete(panel)
  }, [openKey])

  return () => {
    const closed = held && "value" in held ? held.value : []
    const next = toReopen(closed, open, onTheWay.current, (kind) => comesBack(offered.get(kind)?.panel) !== null)
    if (next === undefined) return say({ panel: "", text: NOTHING_TO_REOPEN })
    const target = workspaces.some(({ workspace }) => workspace === next.workspace) ? next.workspace : current
    if (target === null) return
    onTheWay.current.add(next.panel)
    const arrived = target === current ? Promise.resolve() : openWorkspace(connection, target)
    arrived.then(
      () => bringBack((waiting) => [...waiting, { ...next, workspace: target }]),
      (error: unknown) => {
        onTheWay.current.delete(next.panel)
        onFailed(error)
      },
    )
  }
}
