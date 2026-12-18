import { useAtomSet, useAtomValue } from "@effect/atom-react"
import type { BarItem, InputMode } from "../generated/mozaic_ui.ts"
import { barItemsAtom, inputModesAtom, stripSlotAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { useHeld } from "./held.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { Button } from "./kit/Button.tsx"
import { StopButton } from "./StopButton.tsx"
import { STOP, splitBar, WAITING } from "./statusItems.ts"
import { anchorOf, showCard } from "./waitingCard.ts"

type Props = { connection: Connection; stream: string }

type BarProps = Props & { pkg: string; mode: InputMode }

const useBarRows = ({ pkg, mode, stream }: Pick<BarProps, "pkg" | "mode" | "stream">) => {
  const watched = useHeld(useAtomValue(barItemsAtom(`${pkg}/${mode.bar}`, stream, "{}")))
  return splitBar(watched && "value" in watched ? watched.value : [])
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

const isWaiting = (item: BarItem) => item.key === WAITING && item.block._tag === "action"

function WaitingPointer({ item }: { item: BarItem }) {
  if (item.block._tag !== "action") return null
  const { label, payload } = item.block
  const anchor = anchorOf(payload)
  return (
    <Button
      emphasis="quiet"
      size="small"
      className="waiting-pointer"
      onClick={() => anchor !== null && void showCard(document, anchor)}
    >
      {label}
    </Button>
  )
}

function StatusRow({ connection, stream, pkg, mode }: BarProps) {
  const { status, actions } = useBarRows({ pkg, mode, stream })
  const holdSlot = useAtomSet(stripSlotAtom(stream))
  if (status.length === 0 && actions.length === 0) return null
  const stop = actions.find(isStop)?.block
  const others = actions.filter((item) => !isStop(item))
  return (
    <div role="toolbar" aria-label={`${mode.title} status`} className="status-row">
      <KitBlocks
        connection={connection}
        stream={stream}
        pkg={pkg}
        blocks={status.filter((item) => !isWaiting(item)).map((item) => item.block)}
        className="status-blocks"
      />
      {status.filter(isWaiting).map((item) => (
        <WaitingPointer key={item.key} item={item} />
      ))}
      <span className="strip-asks" ref={holdSlot} />
      {(others.length > 0 || stop?._tag === "action") && (
        <span className="status-actions">
          <KitBlocks
            connection={connection}
            stream={stream}
            pkg={pkg}
            blocks={others.map((item) => item.block)}
            className="status-pause"
          />
          {stop?._tag === "action" && (
            <StopButton connection={connection} stream={stream} request={stop.request} payload={stop.payload} />
          )}
        </span>
      )}
    </div>
  )
}

function ClaudeEnd({ connection, stream, pkg, mode }: BarProps) {
  const { end } = useBarRows({ pkg, mode, stream })
  if (end.length === 0) return null
  return (
    <KitBlocks
      connection={connection}
      stream={stream}
      pkg={pkg}
      blocks={end.map((item) => item.block)}
      className="claude-end"
    />
  )
}
