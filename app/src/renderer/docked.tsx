import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useEffect, useRef, useState } from "react"
import { dockKey } from "./apps.ts"
import { aboutAtom, dockedPanelsAtom, dockedSketchIconsAtom, offeredPanelsAtom, pathWantedAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { OpenBeside } from "./panel.ts"
import { panelTitle, panelType } from "./panelTypes.tsx"
import type { RailItem } from "./Sidebar.tsx"

type BodyProps = { connection: Connection; panel: string; kind: string }

function DockedBody({ connection, panel, kind }: BodyProps) {
  const { Body } = panelType(kind)
  const wantPath = useAtomSet(pathWantedAtom)
  const [focused, setFocused] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const held = box.current
    if (!held) return
    const entered = () => setFocused(true)
    const left = (event: FocusEvent) => {
      if (!(event.relatedTarget instanceof Node && held.contains(event.relatedTarget))) setFocused(false)
    }
    held.addEventListener("focusin", entered)
    held.addEventListener("focusout", left)
    return () => {
      held.removeEventListener("focusin", entered)
      held.removeEventListener("focusout", left)
    }
  }, [])
  return (
    <div ref={box} className="docked-body" data-panel={panel}>
      <OpenBeside value={(path, beside, opening) => wantPath({ path, beside, opening })}>
        <Body connection={connection} panel={panel} kind={kind} focused={focused} />
      </OpenBeside>
    </div>
  )
}

export const useDockedItems = (): readonly (readonly [string, RailItem])[] => {
  const docked = useAtomValue(dockedPanelsAtom)
  const abouts = useAtomValue(aboutAtom)
  const offered = useAtomValue(offeredPanelsAtom)
  const icons = useAtomValue(dockedSketchIconsAtom)
  return docked.map(({ panel, kind }) => [
    dockKey(panel),
    {
      kind: "app",
      title: panelTitle(kind, abouts.get(panel)),
      about: offered.get(kind)?.pkg,
      icon: icons.get(panel) ?? offered.get(kind)?.panel.icon ?? "",
      draw: (connection) => <DockedBody connection={connection} panel={panel} kind={kind} />,
      opens: "sidebar",
      docked: panel,
    },
  ])
}
