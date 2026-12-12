import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { Effect } from "effect"
import { AsyncResult } from "effect/reactivity"
import { useEffect, useRef } from "react"
import { connectionAtom, offeredSectionsAtom, panelTablesAtom, railActionTablesAtom, themesAtom } from "./atoms.ts"
import { hiddenReady } from "./bridge.ts"
import type { Connection } from "./connection.ts"
import { APP } from "./kinds.ts"
import { panelType } from "./panelTypes.tsx"
import { useTheme } from "./theme.ts"
import { offeredThemes } from "./themes.ts"

const SETTLED_MS = 500

export const hiddenPanel = () => {
  const found = new URLSearchParams(location.search)
  const panel = found.get("picture")
  const kind = found.get("kind")
  return panel === null || kind === null ? null : { panel, kind }
}

function Drawn({ connection, panel, kind }: { connection: Connection; panel: string; kind: string }) {
  const body = useRef<HTMLDivElement>(null)
  const setPanels = useAtomSet(panelTablesAtom)
  const setThemes = useAtomSet(themesAtom)
  const setOffered = useAtomSet(offeredSectionsAtom)
  const setRailActions = useAtomSet(railActionTablesAtom)
  const themes = useAtomValue(themesAtom)
  const type = panelType(kind)
  const sections = useAtomValue(offeredSectionsAtom)
  const loaded = themes.length > 0 && (kind !== APP || sections.length > 0)

  useEffect(() => {
    Effect.runPromise(connection.listContributions("theme")).then((offered) => setThemes(offeredThemes(offered)))
    Effect.runPromise(connection.listContributions("panel")).then(setPanels)
    if (kind !== APP) return
    Effect.runPromise(connection.listSections()).then(setOffered)
    Effect.runPromise(connection.listContributions("rail-action")).then(setRailActions)
  }, [connection, kind, setOffered, setPanels, setRailActions, setThemes])

  useEffect(() => {
    const held = body.current
    if (!held || !loaded) return
    let settled = setTimeout(hiddenReady, SETTLED_MS)
    const observer = new MutationObserver(() => {
      clearTimeout(settled)
      settled = setTimeout(hiddenReady, SETTLED_MS)
    })
    observer.observe(held, { subtree: true, childList: true, attributes: true, characterData: true })
    return () => {
      clearTimeout(settled)
      observer.disconnect()
    }
  }, [loaded])

  return (
    <section className="tp hidden-panel" data-panel={panel}>
      <header>
        <span className="grow">
          <type.Name panel={panel} kind={kind} />
        </span>
      </header>
      <div ref={body} className="tp-body">
        <type.Body connection={connection} panel={panel} kind={kind} focused={false} />
      </div>
    </section>
  )
}

export function HiddenPanel({ panel, kind }: { panel: string; kind: string }) {
  const connection = useAtomValue(connectionAtom)
  useTheme()
  return AsyncResult.isSuccess(connection) ? <Drawn connection={connection.value} panel={panel} kind={kind} /> : null
}
