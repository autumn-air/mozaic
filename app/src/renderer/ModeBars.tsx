import { useAtomValue } from "@effect/atom-react"
import type { BarItem, InputMode } from "../generated/mozaic_ui.ts"
import { barItemsAtom, inputModesAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { useHeld } from "./held.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { StopButton } from "./StopButton.tsx"

const STOP = "stop"

const STATUS: ReadonlySet<string> = new Set(["opened", "progress", "running", STOP])

type Props = { connection: Connection; stream: string }

type BarProps = Props & { pkg: string; mode: InputMode }

const useBarItems = ({ pkg, mode, stream }: Pick<BarProps, "pkg" | "mode" | "stream">) => {
  const watched = useHeld(useAtomValue(barItemsAtom(`${pkg}/${mode.bar}`, stream, "{}")))
  return watched && "value" in watched ? watched.value : []
}

const useBarModes = () => useAtomValue(inputModesAtom).filter(({ value }) => value.bar !== null)

export function StatusRows({ connection, stream }: Props) {
  return useBarModes().map(({ pkg, value }) => (
    <StatusRow key={`${pkg}/${value.prefix}`} connection={connection} stream={stream} pkg={pkg} mode={value} />
  ))
}

export function ClaudeEnds({ connection, stream }: Props) {
  return useBarModes().map(({ pkg, value }) => (
    <ClaudeEnd key={`${pkg}/${value.prefix}`} connection={connection} stream={stream} pkg={pkg} mode={value} />
  ))
}

const isStop = (item: BarItem) => item.key === STOP && item.block._tag === "action"

function StatusRow({ connection, stream, pkg, mode }: BarProps) {
  const items = useBarItems({ pkg, mode, stream }).filter((item) => STATUS.has(item.key))
  if (items.length === 0) return null
  const stop = items.find(isStop)?.block
  return (
    <div role="toolbar" aria-label={`${mode.title} status`} className="status-row">
      <KitBlocks
        connection={connection}
        stream={stream}
        pkg={pkg}
        blocks={items.filter((item) => !isStop(item)).map((item) => item.block)}
        className="status-blocks"
      />
      {stop?._tag === "action" && (
        <StopButton connection={connection} stream={stream} request={stop.request} payload={stop.payload} />
      )}
    </div>
  )
}

function ClaudeEnd({ connection, stream, pkg, mode }: BarProps) {
  const items = useBarItems({ pkg, mode, stream }).filter((item) => !STATUS.has(item.key))
  if (items.length === 0) return null
  return (
    <KitBlocks
      connection={connection}
      stream={stream}
      pkg={pkg}
      blocks={items.map((item) => item.block)}
      className="claude-end"
    />
  )
}
