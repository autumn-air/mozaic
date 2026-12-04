import { Option, Schema } from "effect"
import { useEffect, useState } from "react"
import type { Streaming } from "../generated/mozaic_ui.ts"
import type { Connection } from "./connection.ts"

export type Piece = { readonly offset: number; readonly text: string }

const Written = Schema.Struct({ key: Schema.String, offset: Schema.Number, text: Schema.String })
const decodeWritten = Schema.decodeUnknownOption(Schema.fromJsonString(Written))

export const tailFrom = (since: number, pieces: readonly Piece[]) => {
  let covered = since
  let tail = ""
  for (const piece of [...pieces].sort((a, b) => a.offset - b.offset)) {
    const end = piece.offset + piece.text.length
    if (end <= covered) continue
    if (piece.offset > covered) break
    tail += piece.text.slice(covered - piece.offset)
    covered = end
  }
  return tail
}

export function useStreamed(connection: Connection, stream: string, pkg: string, streaming: Streaming | null) {
  const [pieces, setPieces] = useState<readonly Piece[]>([])
  const update = streaming === null ? null : `${pkg}/${streaming.update}`
  const key = streaming?.key ?? null
  const since = streaming?.since ?? 0

  useEffect(() => {
    setPieces([])
    if (update === null) return
    return connection.listen((message) => {
      if (message._tag !== "live" || message.strm !== stream || message.typ !== update) return
      const written = Option.getOrUndefined(decodeWritten(message.payload))
      if (written?.key !== key) return
      setPieces((now) => [...now, { offset: written.offset, text: written.text }])
    })
  }, [connection, stream, update, key])

  useEffect(() => setPieces((now) => now.filter((piece) => piece.offset + piece.text.length > since)), [since])

  return streaming === null ? "" : tailFrom(since, pieces)
}
