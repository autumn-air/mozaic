import { Schema } from "effect"
import { U64, WitString } from "@mozaic/wit-json"

export const ContentRef = Schema.Struct({
  hash: WitString,
  bytes: U64,
})
export type ContentRef = typeof ContentRef.Type
