import { Schema, SchemaTransformation } from "effect"

const wellFormed = (s: string) => s.isWellFormed()
const shortestF32 = (n: number) => {
  for (let precision = 1; precision <= 9; precision++) {
    const candidate = Number(n.toPrecision(precision))
    if (Object.is(Math.fround(candidate), n)) return candidate
  }
  return n
}
const int = (minimum: number, maximum: number) => Schema.Int.check(Schema.isBetween({ minimum, maximum }))
const bigint = (minimum: bigint, maximum: bigint) =>
  Schema.BigIntFromString.check(Schema.isBetweenBigInt({ minimum, maximum }))

export const WitBool = Schema.Boolean
export const U8 = int(0, 255)
export const U16 = int(0, 65535)
export const U32 = int(0, 4294967295)
export const S8 = int(-128, 127)
export const S16 = int(-32768, 32767)
export const S32 = int(-2147483648, 2147483647)
export const U64 = bigint(0n, 18446744073709551615n)
export const S64 = bigint(-9223372036854775808n, 9223372036854775807n)
export const F64 = Schema.Finite
const F32_MAX = 3.4028234663852886e38
const F32_ROUNDING_LIMIT = 3.4028235677973366e38
export const F32 = Schema.Finite.check(
  Schema.isBetween({ minimum: -F32_ROUNDING_LIMIT, maximum: F32_ROUNDING_LIMIT, exclusiveMinimum: true, exclusiveMaximum: true })
).pipe(
  Schema.decodeTo(
    Schema.Finite.check(Schema.isBetween({ minimum: -F32_MAX, maximum: F32_MAX })),
    SchemaTransformation.transform({ decode: Math.fround, encode: (n: number) => shortestF32(Math.fround(n)) })
  )
)
export const WitString = Schema.String.check(Schema.makeFilter(wellFormed, { expected: "well-formed UTF-16" }))
export const Char = Schema.String.check(
  Schema.makeFilter((s: string) => wellFormed(s) && [...s].length === 1, { expected: "a single Unicode scalar value" })
)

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
  exitCode: Schema.NullOr(S32),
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
  cursor: Schema.NullOr(Cursor),
})
export type CwdChanged = typeof CwdChanged.Type

export const Sample = Schema.Struct({
  data: Schema.Array(U8),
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
