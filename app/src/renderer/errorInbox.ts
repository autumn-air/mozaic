import { createContext } from "react"
import type { Signal } from "../generated/mozaic_attention.ts"
import type { Connection } from "./connection.ts"
import { ATTENTION, ATTENTION_CLEAR, ATTENTION_RAISE } from "./hosts.ts"
import { firstLine } from "./problems.ts"
import { requested } from "./requests.ts"

export const WINDOW_SOURCE = "mozaic:window"

export const ERROR_KEY = "error:"

const DETAIL_LIMIT = 160

export type ErrorInbox = {
  readonly keep: (key: string, line: string, raw: string, workspace: string | undefined) => void
  readonly drop: (key: string) => void
}

export const NO_INBOX: ErrorInbox = { keep: () => {}, drop: () => {} }

export const ErrorInboxContext = createContext<ErrorInbox>(NO_INBOX)

export const errorKey = (line: string, raw: string) => {
  let hash = 0
  for (const char of `${line}\n${raw}`) hash = (Math.imul(hash, 31) + char.charCodeAt(0)) | 0
  return `${ERROR_KEY}${(hash >>> 0).toString(36)}`
}

const detailOf = (line: string, raw: string) => {
  const first = firstLine(raw.trim()).first.trim()
  if (first === "" || first === line) return undefined
  return first.length > DETAIL_LIMIT ? `${first.slice(0, DETAIL_LIMIT)}…` : first
}

export const raiseOf = (key: string, line: string, raw: string, workspace: string | undefined) =>
  JSON.stringify({
    key,
    severity: "bad",
    title: line,
    ...(detailOf(line, raw) === undefined ? {} : { detail: detailOf(line, raw) }),
    ...(workspace === undefined ? {} : { workspace }),
    actions: [],
  })

export const staleErrorKeys = (signals: readonly Signal[], live: ReadonlySet<string>) =>
  signals
    .filter(({ source, key }) => source === WINDOW_SOURCE && key.startsWith(ERROR_KEY) && !live.has(key))
    .map(({ key }) => key)

export const inboxOf = (connection: Connection): ErrorInbox & { readonly live: ReadonlySet<string> } => {
  const live = new Set<string>()
  const ask = (type: string, payload: string) => void requested({ connection, stream: ATTENTION }, type, payload)
  return {
    live,
    keep: (key, line, raw, workspace) => {
      live.add(key)
      ask(ATTENTION_RAISE, raiseOf(key, line, raw, workspace))
    },
    drop: (key) => {
      live.delete(key)
      ask(ATTENTION_CLEAR, JSON.stringify({ key }))
    },
  }
}
