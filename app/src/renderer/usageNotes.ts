import { useAtomValue } from "@effect/atom-react"
import { useEffect, useRef } from "react"
import { commandTablesAtom, type OfferedPanel, offeredPanelsAtom } from "./atoms.ts"
import { isCommandKey, type Offered, offeredCommands } from "./commands.ts"
import type { Connection } from "./connection.ts"
import { NOTE_AVAILABLE, NOTE_COMMAND, NOTE_PANEL_TITLES } from "./hosts.ts"
import { TUNE } from "./kinds.ts"
import { answered } from "./requests.ts"

export const MOST_IDS = 400

type Id = { readonly pkg: string; readonly id: string }

const COMMAND_PREFIX = "command/"

const unique = (ids: readonly Id[]): readonly Id[] => {
  const seen = new Set<string>()
  return ids
    .filter(({ pkg, id }) => {
      const key = `${pkg}\n${id}`
      if (seen.has(key)) return false
      seen.add(key)
      return true
    })
    .sort((a, b) => (a.pkg + a.id < b.pkg + b.id ? -1 : 1))
    .slice(0, MOST_IDS)
}

export const availablePayload = (commands: readonly Offered[], panels: readonly OfferedPanel[]): string =>
  JSON.stringify({
    commands: unique(commands.map(({ pkg, command }) => ({ pkg, id: command.id }))),
    panels: unique(panels.map(({ pkg, kind }) => ({ pkg, id: kind }))),
  })

export const panelTitlesPayload = (panels: readonly OfferedPanel[]): string =>
  JSON.stringify({
    titles: unique(panels.map(({ pkg, kind }) => ({ pkg, id: kind })))
      .map(({ id }) => ({ kind: id, title: panels.find((offered) => offered.kind === id)?.panel.title ?? "" }))
      .filter(({ title }) => title !== ""),
  })

export const commandRun = (key: string): Id | null => {
  if (!isCommandKey(key)) return null
  const rest = key.slice(COMMAND_PREFIX.length)
  const slash = rest.indexOf("/")
  return slash < 1 ? null : { pkg: rest.slice(0, slash), id: rest.slice(slash + 1) }
}

export const noteCommandRun = (connection: Connection, key: string) => {
  const run = commandRun(key)
  if (run === null) return
  answered({ connection, stream: TUNE }, NOTE_COMMAND, JSON.stringify(run)).catch(() => undefined)
}

export const useAvailableNotes = (connection: Connection) => {
  const commands = offeredCommands(useAtomValue(commandTablesAtom))
  const panels = [...useAtomValue(offeredPanelsAtom).values()]
  const payload = availablePayload(commands, panels)
  const sent = useRef("")
  useEffect(() => {
    if (sent.current === payload) return
    sent.current = payload
    answered({ connection, stream: TUNE }, NOTE_AVAILABLE, payload).catch(() => undefined)
  }, [connection, payload])
  const titles = panelTitlesPayload(panels)
  const titled = useRef("")
  useEffect(() => {
    if (titled.current === titles) return
    titled.current = titles
    answered({ connection, stream: TUNE }, NOTE_PANEL_TITLES, titles).catch(() => undefined)
  }, [connection, titles])
}
