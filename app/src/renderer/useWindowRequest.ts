import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { appKey } from "./apps.ts"
import { appWantedAtom, openThreadsAtom, panelSubjectsAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { CATALOG, CATALOG_SHOW, EXTENSIONS_APP } from "./hosts.ts"
import { useShowPanel } from "./PanelChip.tsx"
import { requested } from "./requests.ts"
import { panelOfSubject } from "./threads.ts"
import { isWindowRequest, windowRequestOf } from "./windowRequests.ts"

const NO_THREAD = "That thread isn't open in any panel"

const anchorIn = (panel: string) => {
  const box = document.querySelector(`section[data-panel="${CSS.escape(panel)}"]`)?.getBoundingClientRect()
  const top = (box?.top ?? 0) + 48
  return { left: (box?.left ?? 0) + 24, top, bottom: top }
}

export const useWindowRequest = (connection: Connection, onProblem: (problem: string) => void) => {
  const showPanel = useShowPanel(connection, onProblem)
  const setWanted = useAtomSet(appWantedAtom)
  const setOpen = useAtomSet(openThreadsAtom)
  const subjects = useAtomValue(panelSubjectsAtom)
  const showThread = (thread: string, subject: string) => {
    const panel = [...subjects].find(([, held]) => held === subject)?.[0] ?? panelOfSubject(subject) ?? undefined
    if (panel === undefined) return onProblem(NO_THREAD)
    showPanel(panel)
    requestAnimationFrame(() => {
      const anchor = anchorIn(panel)
      setOpen({ panel, subject, threads: [thread], anchor, anchorOf: () => anchorIn(panel), reveal: true })
    })
  }
  const showExtension = (pkg: string) => {
    setWanted(appKey(EXTENSIONS_APP))
    requested({ connection, stream: CATALOG }, CATALOG_SHOW, JSON.stringify({ pkg })).then((problem) => {
      if (problem) onProblem(problem)
    })
  }
  return (request: string, payload: string): boolean => {
    if (!isWindowRequest(request)) return false
    const asked = windowRequestOf(request, payload)
    if (asked?.kind === "panel") showPanel(asked.panel)
    else if (asked?.kind === "app") setWanted(asked.app)
    else if (asked?.kind === "extension") showExtension(asked.pkg)
    else if (asked?.kind === "thread") showThread(asked.thread, asked.subject)
    else onProblem(`Mozaic doesn't know how to ${request}`)
    return true
  }
}
