import { useAtomValue } from "@effect/atom-react"
import { Cause } from "effect"
import { AsyncResult } from "effect/reactivity"
import { useMemo } from "react"
import type { Stored } from "../generated/mozaic_ui.ts"
import { textAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { useHeld } from "./held.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { Problem } from "./Problem.tsx"
import { storedDrawing } from "./stored.ts"

type Props = { connection: Connection; stream: string; pkg: string; stored: Stored; marks?: string | undefined }

export function StoredBlocks({ connection, stream, pkg, stored, marks }: Props) {
  const result = useAtomValue(textAtom(stored.content))
  const text = useHeld(result)
  const drawing = useMemo(() => (text === undefined ? undefined : storedDrawing(text)), [text])
  if (drawing === undefined) return AsyncResult.isFailure(result) ? <Problem text={Cause.pretty(result.cause)} /> : null
  if ("problem" in drawing) return <p className="status">{drawing.problem}</p>
  return (
    <KitBlocks
      connection={connection}
      stream={stream}
      pkg={pkg}
      blocks={drawing.blocks}
      className="offered kit-stored"
      marks={marks}
    />
  )
}
