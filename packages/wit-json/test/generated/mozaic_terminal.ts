import { Schema } from "effect"
import { Bytes, Char, F32, F64, OptionalField, S16, S32, S64, S8, U16, U32, U64, U8, WitBool, WitString } from "@mozaic/wit-json"

export const SessionId = WitString.pipe(Schema.brand("SessionId"))
export type SessionId = typeof SessionId.Type

export const BlockId = WitString.pipe(Schema.brand("BlockId"))
export type BlockId = typeof BlockId.Type

export const StreamKind = Schema.Literals(["stdout", "stderr"])
export type StreamKind = typeof StreamKind.Type

export const BlockFlags = Schema.Struct({
  collapsed: WitBool,
  pinned: WitBool,
  hasError: WitBool,
})
export type BlockFlags = typeof BlockFlags.Type

export const BlockStarted = Schema.Struct({
  session: SessionId,
  block: BlockId,
  command: WitString,
  cwd: WitString,
  startedAtMs: U64,
})
export type BlockStarted = typeof BlockStarted.Type

export const BlockExited = Schema.Struct({
  session: SessionId,
  block: BlockId,
  exitCode: OptionalField(S32),
  durationMs: U64,
  flags: BlockFlags,
})
export type BlockExited = typeof BlockExited.Type

export const OutputChunk = Schema.Struct({
  block: BlockId,
  stream: StreamKind,
  lines: Schema.Array(WitString),
})
export type OutputChunk = typeof OutputChunk.Type

export const Cursor = Schema.Struct({
  line: S64,
  column: U32,
})
export type Cursor = typeof Cursor.Type

export const CwdSource = Schema.Union([
  Schema.TaggedStruct("prompt", {}),
  Schema.TaggedStruct("process", { value: U32 }),
  Schema.TaggedStruct("manual", { value: WitString }),
])
export type CwdSource = typeof CwdSource.Type

export const CwdChanged = Schema.Struct({
  session: SessionId,
  path: WitString,
  source: CwdSource,
  cursor: OptionalField(Cursor),
})
export type CwdChanged = typeof CwdChanged.Type

export const Sample = Schema.Struct({
  data: Bytes,
  byte: U8,
  ratio: F64,
  scale: F32,
  small: S8,
  medium: U16,
  first: Char,
  span: Schema.Tuple([U32, S16]),
  enabled: WitBool,
})
export type Sample = typeof Sample.Type

export const Event = Schema.Union([
  Schema.TaggedStruct("blockStarted", BlockStarted.fields),
  Schema.TaggedStruct("blockExited", BlockExited.fields),
  Schema.TaggedStruct("output", OutputChunk.fields),
  Schema.TaggedStruct("cwdChanged", CwdChanged.fields),
  Schema.TaggedStruct("sample", Sample.fields),
  Schema.TaggedStruct("cleared", {}),
  Schema.TaggedStruct("renamed", { value: WitString }),
])
export type Event = typeof Event.Type

export const RunError = Schema.Union([
  Schema.TaggedStruct("sessionNotFound", { value: SessionId }),
  Schema.TaggedStruct("sessionBusy", {}),
  Schema.TaggedStruct("rejected", { value: WitString }),
])
export type RunError = typeof RunError.Type

export const RunReply = Schema.Struct({
  outcome: Schema.Union([Schema.TaggedStruct("ok", { value: BlockId }), Schema.TaggedStruct("err", { value: RunError })]),
  ack: Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })]),
})
export type RunReply = typeof RunReply.Type

export const Fixture = Schema.Struct({
  events: Schema.Array(Event),
  replies: Schema.Array(RunReply),
})
export type Fixture = typeof Fixture.Type
