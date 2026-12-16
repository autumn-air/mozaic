import { Schema } from "effect"
import { type ReactNode, useEffect, useMemo, useState } from "react"
import { type Block, Content, type Sent } from "../generated/mozaic_ui.ts"
import type { Connection } from "./connection.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { Problem } from "./Problem.tsx"
import type { PanelMemory } from "./panelMemory.ts"
import { answered, failure } from "./requests.ts"
import { rowUnfolds } from "./rowUnfolds.ts"

const decodeBlocks = Schema.decodeUnknownSync(Content)

const UNFOLD_LABEL = "Showing the row's details"

type Answer = { readonly blocks: readonly Block[] } | { readonly reason: string }

type Props = {
  connection: Connection
  stream: string
  pkg: string
  label: string
  rowKey: string | null
  unfold: Sent | null
  memory?: PanelMemory
}

export function Unfoldable({
  connection,
  stream,
  pkg,
  label,
  rowKey,
  unfold,
  memory = rowUnfolds,
  children,
}: Props & { children: ReactNode }) {
  const remembered = rowKey !== null && memory.recall(pkg).folds?.[rowKey] === true
  const [open, setOpen] = useState(remembered)
  const [answer, setAnswer] = useState<Answer>()
  const [attempt, setAttempt] = useState(0)
  const wanted = useMemo(() => ({ unfold, attempt }), [unfold, attempt])
  const showing = open && unfold !== null

  useEffect(() => {
    if (!showing || wanted.unfold === null) return
    const { unfold } = wanted
    let current = true
    answered({ connection, stream }, `${pkg}/${unfold.request}`, unfold.payload).then(
      (reply) => {
        if (current) setAnswer({ blocks: decodeBlocks(reply) })
      },
      (error: unknown) => {
        if (current) setAnswer({ reason: failure(error) })
      },
    )
    return () => {
      current = false
    }
  }, [showing, wanted, connection, stream, pkg])

  if (unfold === null) return children

  const toggle = () => {
    setOpen(!open)
    if (rowKey !== null) memory.remember(pkg, { folds: { [rowKey]: !open } })
  }

  return (
    <div className="unfoldable">
      <div className="unfold-line">
        <button type="button" className="unfold-caret" aria-label={label} aria-expanded={open} onClick={toggle}>
          <span aria-hidden="true">{open ? "▾" : "▸"}</span>
        </button>
        {children}
      </div>
      {showing && answer !== undefined && (
        <div className="unfold-body">
          {"reason" in answer ? (
            <Problem
              text={answer.reason}
              label={UNFOLD_LABEL}
              inline
              className="unfold-failed"
              onRetry={() => {
                setAnswer(undefined)
                setAttempt(attempt + 1)
              }}
            />
          ) : (
            <KitBlocks connection={connection} stream={stream} pkg={pkg} blocks={answer.blocks} />
          )}
        </div>
      )}
    </div>
  )
}
