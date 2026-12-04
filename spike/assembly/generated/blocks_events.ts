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

export const StyledRun = Schema.Struct({
  text: WitString,
  fg: U32,
  bg: U32,
  flags: U16,
  cells: U16,
})
export type StyledRun = typeof StyledRun.Type

export const OutputLine = Schema.Struct({
  runs: Schema.Array(StyledRun),
  wrapped: WitBool,
})
export type OutputLine = typeof OutputLine.Type

export const SessionStarted = Schema.Struct({
  shell: WitString,
  home: WitString,
  startedAtMs: U64,
})
export type SessionStarted = typeof SessionStarted.Type

export const BlockStarted = Schema.Struct({
  block: U32,
  command: WitString,
  cwd: WitString,
})
export type BlockStarted = typeof BlockStarted.Type

export const BlockFinished = Schema.Struct({
  block: U32,
  command: WitString,
  cwd: WitString,
  exitCode: Schema.NullOr(S32),
  durationMs: U32,
  hiddenLines: U32,
  lines: Schema.Array(OutputLine),
})
export type BlockFinished = typeof BlockFinished.Type

export const AgentTool = Schema.Struct({
  title: WitString,
  kind: WitString,
  status: WitString,
  output: WitString,
  exitCode: Schema.NullOr(S32),
  explanation: Schema.NullOr(WitString),
  input: Schema.NullOr(WitString),
})
export type AgentTool = typeof AgentTool.Type

export const AgentTurnStarted = Schema.Struct({
  turn: U32,
  prompt: WitString,
  cwd: WitString,
})
export type AgentTurnStarted = typeof AgentTurnStarted.Type

export const AgentPart = Schema.Union([
  Schema.TaggedStruct("text", { value: WitString }),
  Schema.TaggedStruct("tool", { value: U32 }),
])
export type AgentPart = typeof AgentPart.Type

export const AgentTurnFinished = Schema.Struct({
  turn: U32,
  prompt: WitString,
  cwd: WitString,
  contextNote: Schema.NullOr(WitString),
  text: WitString,
  tools: Schema.Array(AgentTool),
  parts: Schema.NullOr(Schema.Array(AgentPart)),
  stopReason: WitString,
  durationMs: U32,
})
export type AgentTurnFinished = typeof AgentTurnFinished.Type

export const Event = Schema.Union([
  Schema.TaggedStruct("sessionStarted", SessionStarted.fields),
  Schema.TaggedStruct("cwdChanged", { value: WitString }),
  Schema.TaggedStruct("blockStarted", BlockStarted.fields),
  Schema.TaggedStruct("blockFinished", BlockFinished.fields),
  Schema.TaggedStruct("agentTurnStarted", AgentTurnStarted.fields),
  Schema.TaggedStruct("agentTurnFinished", AgentTurnFinished.fields),
  Schema.TaggedStruct("docOpened", { value: WitString }),
  Schema.TaggedStruct("docClosed", {}),
  Schema.TaggedStruct("streamCleared", { value: U64 }),
])
export type Event = typeof Event.Type

export const StreamItem = Schema.Union([
  Schema.TaggedStruct("block", BlockFinished.fields),
  Schema.TaggedStruct("restarted", SessionStarted.fields),
  Schema.TaggedStruct("agentTurn", AgentTurnFinished.fields),
  Schema.TaggedStruct("newSession", { value: U64 }),
])
export type StreamItem = typeof StreamItem.Type

export const StreamState = Schema.Struct({
  items: Schema.Array(StreamItem),
  cwd: WitString,
  doc: Schema.NullOr(WitString),
})
export type StreamState = typeof StreamState.Type
