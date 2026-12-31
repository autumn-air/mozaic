import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { Effect } from "effect"
import { useEffect } from "react"
import { idAfter, OPEN_WORKSPACE, THEME } from "../main/menuLists.ts"
import { WELCOME, WHATS_NEW } from "./apps.ts"
import {
  commandTablesAtom,
  listed,
  offeredPanelsAtom,
  openedAtom,
  scratchAtom,
  settingsDialogAtom,
  stoppableAtom,
  themeChoiceAtom,
  themesAtom,
  workspacesAtom,
} from "./atoms.ts"
import { sendMenuLists } from "./bridge.ts"
import { menuEntries, offeredCommands } from "./commands.ts"
import type { Connection } from "./connection.ts"
import { useHeld } from "./held.ts"
import { useAskAgent } from "./inTerminal.ts"
import { CANVAS } from "./kinds.ts"
import { useMenuCommands } from "./menu.ts"
import { ABOUT_MOZAIC, menuListsOf, paletteStart, settingsPlace } from "./menuCommands.ts"
import { closeWorkspace, openWorkspace } from "./panels.ts"
import { panelType } from "./panelTypes.tsx"
import type { ArrangedRail } from "./Rail.tsx"
import { REOPEN_CLOSED } from "./reopening.ts"
import { failure } from "./requests.ts"
import { useReopenClosed } from "./useReopenClosed.ts"

type Props = {
  connection: Connection
  rail: ArrangedRail
  titles: (app: string) => string | undefined
  onShowApp: (app: string) => void
  onProblem: (problem: string) => void
}

export function MenuHost({ connection, rail, titles, onShowApp, onProblem }: Props) {
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const opened = useHeld(useAtomValue(openedAtom))
  const current = opened && "value" in opened ? opened.value : null
  const themes = useAtomValue(themesAtom)
  const { theme } = useAtomValue(themeChoiceAtom)
  const offered = useAtomValue(offeredPanelsAtom)
  const setScratch = useAtomSet(scratchAtom)
  const setDialog = useAtomSet(settingsDialogAtom)
  const askAgent = useAskAgent()
  const contributed = menuEntries(offeredCommands(useAtomValue(commandTablesAtom)))
  const stoppable = useAtomValue(stoppableAtom) > 0

  const names = [...rail.shown("left"), ...rail.shown("right")].flatMap((app) => titles(app) ?? [])
  const lists = JSON.stringify(menuListsOf(workspaces, names, themes, theme, stoppable, contributed))

  useEffect(() => sendMenuLists(JSON.parse(lists)), [lists])

  const fail = (error: unknown) => onProblem(failure(error))

  const reopenClosed = useReopenClosed(connection, workspaces, current, fail)

  const closeCurrent = () => {
    const closing = workspaces.find(({ workspace }) => workspace === current)
    if (closing === undefined) return
    const end = (panel: string, kind: string) => panelType(kind).end(connection, panel, offered.get(kind))
    closeWorkspace(connection, closing, workspaces, end).catch(fail)
  }

  useMenuCommands((command) => {
    const start = paletteStart(command)
    if (start !== undefined) return setScratch({ stage: "picking", start })
    const place = settingsPlace(command)
    if (place !== undefined) return setDialog(place)
    const workspace = idAfter(OPEN_WORKSPACE, command)
    if (workspace !== null) return void openWorkspace(connection, workspace).catch(fail)
    const chosen = idAfter(THEME, command)
    if (chosen !== null) return void Effect.runPromise(connection.saveSetting(CANVAS, ["theme"], chosen)).catch(fail)
    if (command === "close-workspace") return closeCurrent()
    if (command === REOPEN_CLOSED) return reopenClosed()
    if (command === "show-welcome") return onShowApp(WELCOME)
    if (command === "show-whats-new") return onShowApp(WHATS_NEW)
    if (command === "ask-agent") return askAgent()?.()
    if (command === "ask-about-mozaic") return askAgent(ABOUT_MOZAIC)?.()
  })

  return null
}
