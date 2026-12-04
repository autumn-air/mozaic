import { Schema } from "effect"
import { OptionalField, S32, U32, U64, WitBool, WitString } from "@mozaic/wit-json"

export const BlockId = WitString.pipe(Schema.brand("BlockId"))
export type BlockId = typeof BlockId.Type

export const Block = Schema.Struct({
  block: BlockId,
  command: WitString,
  exitCode: OptionalField(S32),
})
export type Block = typeof Block.Type

export const RunError = Schema.Union([
  Schema.TaggedStruct("sessionBusy", {}),
  Schema.TaggedStruct("rejected", { value: WitString }),
])
export type RunError = typeof RunError.Type

export const BlockStarted = Schema.Struct({
  block: BlockId,
  command: WitString,
})
export type BlockStarted = typeof BlockStarted.Type

export const BlockExited = Schema.Struct({
  block: BlockId,
  exitCode: OptionalField(S32),
  durationMs: U64,
})
export type BlockExited = typeof BlockExited.Type

export const Run = Schema.Struct({
  command: WitString,
  cwd: WitString,
})
export type Run = typeof Run.Type

export const RunReply = Schema.Union([Schema.TaggedStruct("ok", { value: BlockId }), Schema.TaggedStruct("err", { value: RunError })])
export type RunReply = typeof RunReply.Type

export const Clear = Schema.Struct({})
export type Clear = typeof Clear.Type

export const ClearReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: Schema.Null })])
export type ClearReply = typeof ClearReply.Type

export const SessionBusy = Schema.Struct({})
export type SessionBusy = typeof SessionBusy.Type

export const SessionBusyReply = WitBool
export type SessionBusyReply = typeof SessionBusyReply.Type

export const LastBlocks = Schema.Struct({
  count: U32,
})
export type LastBlocks = typeof LastBlocks.Type

export const LastBlocksReply = Schema.Array(Block)
export type LastBlocksReply = typeof LastBlocksReply.Type

export const facts = {
  "mozaic:blocks/block-started": BlockStarted,
  "mozaic:blocks/block-exited": BlockExited,
} as const

export const requests = {
  "mozaic:blocks/run": { payload: Run, reply: RunReply },
  "mozaic:blocks/clear": { payload: Clear, reply: ClearReply },
} as const

export const queries = {
  "mozaic:blocks/session-busy": { args: SessionBusy, reply: SessionBusyReply },
  "mozaic:blocks/last-blocks": { args: LastBlocks, reply: LastBlocksReply },
} as const
