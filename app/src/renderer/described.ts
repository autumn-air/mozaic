import { useAtomValue } from "@effect/atom-react"
import { useEffect, useLayoutEffect, useRef, useState } from "react"
import type { Selection } from "../generated/mozaic_ui.ts"
import { appOfPanel } from "./apps.ts"
import { aboutAtom, offeredPanelsAtom, panelEntriesAtom } from "./atoms.ts"
import type { Point } from "./canvas.ts"
import type { Connection } from "./connection.ts"
import type { DiagramElement } from "./diagramElement.ts"
import { panelMenuChoices } from "./panelMenu.ts"
import { requested } from "./requests.ts"
import { useSelectionMenu } from "./Selections.tsx"
import { bareSelection, labelled } from "./selections.ts"

type Describe = () => Selection | Promise<Selection>

const described = new Map<string, () => Promise<Selection>>()

type DescribeElement = (element: DiagramElement) => Selection | null

const describedElements = new Map<string, DescribeElement>()

export const useDescribesElements = (panel: string, describe: DescribeElement) => {
  const latest = useRef(describe)
  useLayoutEffect(() => {
    latest.current = describe
  })
  useEffect(() => {
    const entry: DescribeElement = (element) => latest.current(element)
    describedElements.set(panel, entry)
    return () => {
      if (describedElements.get(panel) === entry) describedElements.delete(panel)
    }
  }, [panel])
}

const describedElement = (panel: string, element: DiagramElement | undefined) =>
  element === undefined ? null : (describedElements.get(panel)?.(element) ?? null)

export const useDescribes = (panel: string, describe: Describe) => {
  const latest = useRef(describe)
  useLayoutEffect(() => {
    latest.current = describe
  })
  useEffect(() => {
    const entry = async () => latest.current()
    described.set(panel, entry)
    return () => {
      if (described.get(panel) === entry) described.delete(panel)
    }
  }, [panel])
}

export const describedPanel = async (panel: string, about: string | null): Promise<Selection> => {
  const shown = await (described.get(panel)?.() ?? bareSelection(panel, about))
  return { ...shown, about: shown.about ?? about }
}

export const usePanelAbout = (panel: string, kind: string) => {
  const offered = useAtomValue(offeredPanelsAtom).get(kind)
  return offered?.pkg ?? appOfPanel(panel)?.split("/")[0] ?? null
}

const ASKED_BELOW = 80

const frameAt = (panel: string): Point => {
  const frame = document.querySelector(`[data-panel="${CSS.escape(panel)}"]`)?.getBoundingClientRect()
  return frame ? { x: frame.left + 12, y: frame.top + ASKED_BELOW } : { x: 12, y: ASKED_BELOW }
}

export const usePanelChoices = (connection: Connection, panel: string, kind: string, element?: DiagramElement) => {
  const about = usePanelAbout(panel, kind)
  const name = useAtomValue(aboutAtom).get(panel)?.name ?? null
  const actionsFor = useSelectionMenu(connection)
  const own = useAtomValue(panelEntriesAtom(kind, panel))
  const [selection, setSelection] = useState<Selection>()
  useEffect(() => {
    let current = true
    describedPanel(panel, about)
      .catch(() => bareSelection(panel, about))
      .then((shown) => {
        if (current) setSelection(shown)
      })
    return () => {
      current = false
    }
  }, [panel, about])
  const picked = describedElement(panel, element)
  if (picked !== null) return actionsFor(picked, frameAt(panel))
  const kinds =
    own === null
      ? []
      : panelMenuChoices(own.entries, ({ request, payload }) =>
          requested({ connection, stream: panel }, `${own.pkg}/${request}`, payload),
        )
  return [...kinds, ...actionsFor(labelled(selection ?? bareSelection(panel, about), name), frameAt(panel))]
}
