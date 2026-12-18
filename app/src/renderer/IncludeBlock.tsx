import { useAtomValue } from "@effect/atom-react"
import { createContext, useContext } from "react"
import type { Included } from "../generated/mozaic_ui.ts"
import { includedAtom, linkedTerminalAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { useHeld } from "./held.ts"
import { type IncludeShown, included, includeStream, MOST_NESTED, queryParts } from "./include.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { tip } from "./kit/tip.ts"

const Depth = createContext(0)

type Props = { connection: Connection; stream: string; include: Included }

function State({ text, failed = false }: { text: string; failed?: boolean }) {
  return (
    <p className={failed ? "kit-include-state failed" : "kit-include-state"} role="status" {...tip(text)}>
      {text}
    </p>
  )
}

type ViewProps = {
  connection: Connection
  stream: string
  query: string
  pkg: string
  shown: IncludeShown | undefined
}

export function IncludeView({ connection, stream, query, pkg, shown }: ViewProps) {
  const depth = useContext(Depth)
  if (shown === undefined) return <State text={included.loading(query)} />
  if ("unanswered" in shown) return <State text={included.failed(query, shown.unanswered)} failed />
  if (shown.blocks.length === 0) return <State text={included.nothing(query)} />
  return (
    <Depth.Provider value={depth + 1}>
      <KitBlocks connection={connection} stream={stream} pkg={pkg} blocks={shown.blocks} className="kit-include" />
    </Depth.Provider>
  )
}

function Watching({ connection, stream, include, query, pkg }: Props & { query: string; pkg: string }) {
  const shown = useHeld(useAtomValue(includedAtom(stream, query, include.args ?? "{}")))
  return <IncludeView connection={connection} stream={stream} query={query} pkg={pkg} shown={shown} />
}

export function IncludeBlock({ connection, stream, include }: Props) {
  const depth = useContext(Depth)
  const terminal = useAtomValue(linkedTerminalAtom(stream))
  const parts = queryParts(include.query)
  if (parts === null) return <State text={included.failed(include.query, "name it as package/query.")} failed />
  if (depth >= MOST_NESTED) return <State text={included.tooDeep(include.query)} failed />
  const on = includeStream(include.on, stream, terminal)
  if (on === null) return <State text={included.noTerminal(include.query)} failed />
  return <Watching connection={connection} stream={on} include={include} query={include.query} pkg={parts.pkg} />
}
