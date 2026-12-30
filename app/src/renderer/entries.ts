import { useAtomValue } from "@effect/atom-react"
import { useContext } from "react"
import type { Asked, Entry } from "../generated/mozaic_ui.ts"
import { listed, offeredPanelsAtom, workspacesAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { useHeld } from "./held.ts"
import { SKETCH } from "./kinds.ts"
import { useShowPanel } from "./PanelChip.tsx"
import { closeWorkspace } from "./panels.ts"
import { panelType } from "./panelTypes.tsx"
import { merged } from "./places.ts"
import { answered, failure, requested, settingsSaved } from "./requests.ts"
import { mayOpen } from "./sketchLinks.ts"
import { UndoOffers } from "./undo.ts"
import { useWindowRequest } from "./useWindowRequest.ts"

type Runner = {
  readonly connection: Connection
  readonly stream: string
  readonly pkg: string
  readonly onProblem: (problem: string) => void
  readonly onAsk: (asked: Asked, pkg: string) => void
}

export const useEntries = ({ connection, stream, pkg, onProblem, onAsk }: Runner) => {
  const showPanel = useShowPanel(connection, onProblem)
  const windowRequest = useWindowRequest(connection, onProblem)
  const offer = useContext(UndoOffers)
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const offered = useAtomValue(offeredPanelsAtom)
  const end = (panel: string, kind: string) => panelType(kind).end(connection, panel, offered.get(kind))
  const sendAs = (from: string, request: string, payload: string) =>
    requested({ connection, stream }, `${from}/${request}`, payload, offer).then((problem) => {
      if (problem) onProblem(problem)
    })
  const openLink = (from: string, url: string) => {
    if (from !== SKETCH) {
      window.open(url)
      return
    }
    mayOpen({ connection, stream }, url).then((allowed) => allowed && window.open(url))
  }
  const runAs = (from: string, { does }: Entry) => {
    if (does._tag === "request" && !windowRequest(does.request, does.payload)) sendAs(from, does.request, does.payload)
    if (does._tag === "ask") onAsk(does, from)
    if (does._tag === "link") openLink(from, does.value)
    if (does._tag === "copy")
      navigator.clipboard.writeText(does.value).catch((error: unknown) => onProblem(failure(error)))
    if (does._tag === "copyAnswer")
      answered({ connection, stream }, `${from}/${does.request}`, does.payload)
        .then((text) => navigator.clipboard.writeText(String(text)))
        .catch((error: unknown) => onProblem(failure(error)))
    if (does._tag === "panel") showPanel(does.value)
    if (does._tag === "closeWorkspace") {
      const closing = workspaces.find((each) => each.workspace === does.value)
      if (closing)
        closeWorkspace(connection, closing, workspaces, end).catch((error: unknown) => onProblem(failure(error)))
    }
    if (does._tag === "setting")
      settingsSaved(connection, from, does.value).then((problem) => {
        if (problem) onProblem(problem)
      })
  }
  const run = (entry: Entry) => runAs(pkg, entry)
  const answerAs = (from: string, asked: Asked, text: string) =>
    sendAs(from, asked.request, merged(asked.payload, asked.field, text))
  const answer = (asked: Asked, text: string) => answerAs(pkg, asked, text)
  return { run, runAs, answer, answerAs }
}
