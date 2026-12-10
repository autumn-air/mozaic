import { useAtomValue } from "@effect/atom-react"
import { useContext, useState } from "react"
import type { Asked } from "../generated/mozaic_ui.ts"
import type { OfferedContribution } from "../generated/mozaic_window.ts"
import { placedItemsAtom, type RowItem, rowItemsAtom, rowKey } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { useEntries } from "./entries.ts"
import { ItemView } from "./ItemSegment.tsx"
import { inputClass } from "./kit/Field.tsx"
import { useShown } from "./lingering.ts"
import { ClaudeEnds } from "./ModeBars.tsx"
import { NameField } from "./NameField.tsx"
import { itemsIn } from "./places.ts"
import { TerminalMenu } from "./TerminalMenu.tsx"
import { TerminalTuned } from "./terminalTuning.ts"

type Asking = { readonly pkg: string; readonly asked: Asked }

type ChipProps = {
  connection: Connection
  stream: string
  row: RowItem
  lead: boolean
  onProblem: (problem: string) => void
}

function RowChip({ connection, stream, row: { pkg, item }, lead, onProblem }: ChipProps) {
  const shown = useShown(`${stream}\n${pkg}\n${item.text}\n${item.detail}`, item.placing?.quiet)
  if (!shown) return null
  return <ItemView connection={connection} stream={stream} pkg={pkg} item={item} lead={lead} onProblem={onProblem} />
}

const keyOf = ({ pkg, item }: RowItem) => `${pkg}\n${item.text}\n${item.detail}`

const useRow = (stream: string, offered: readonly OfferedContribution[], place: string | null) =>
  useAtomValue(
    rowItemsAtom(
      rowKey(
        stream,
        itemsIn(offered, place).map(({ pkg, query, shownWhile }) => ({ pkg, query, shownWhile })),
      ),
    ),
  )

export function PromptLine({ connection, stream }: { connection: Connection; stream: string }) {
  const offered = useAtomValue(placedItemsAtom)
  const { head, lead, trail } = useContext(TerminalTuned)
  const [problem, setProblem] = useState<string>()
  const [asking, setAsking] = useState<Asking | null>(null)
  const { runAs, answerAs } = useEntries({
    connection,
    stream,
    pkg: "",
    onProblem: setProblem,
    onAsk: (asked, pkg) => setAsking({ pkg, asked }),
  })
  const heads = useRow(stream, offered, head)
  const leads = useRow(stream, offered, lead)
  const trails = useRow(stream, offered, trail)
  return (
    <div className="prompt-line">
      <TerminalMenu
        connection={connection}
        stream={stream}
        head={heads[0]}
        rows={[...leads, ...trails]}
        run={runAs}
        onProblem={setProblem}
      />
      {asking ? (
        <NameField
          initial=""
          placeholder={asking.asked.placeholder}
          className={inputClass("short", true)}
          asking
          onDone={(text) => {
            setAsking(null)
            answerAs(asking.pkg, asking.asked, text)
          }}
          onCancel={() => setAsking(null)}
        />
      ) : (
        leads.map((row) => (
          <RowChip key={keyOf(row)} connection={connection} stream={stream} row={row} lead onProblem={setProblem} />
        ))
      )}
      <span className="grow" />
      {trails.map((row) => (
        <RowChip
          key={keyOf(row)}
          connection={connection}
          stream={stream}
          row={row}
          lead={false}
          onProblem={setProblem}
        />
      ))}
      <ClaudeEnds connection={connection} stream={stream} />
      {problem && (
        <button type="button" className="prompt-problem status bad" onClick={() => setProblem(undefined)}>
          {problem}
        </button>
      )}
    </div>
  )
}
