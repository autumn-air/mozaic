import { Schema } from "effect"
import { OptionalField, U32, WitBool, WitString } from "@mozaic/wit-json"

export const Any = Schema.Struct({
  type: WitString,
  self: U32,
  gen: WitBool,
  try: OptionalField(U32),
  URLPath: WitString,
  pathURL: WitString,
})
export type Any = typeof Any.Type

export const Mode = Schema.Literals(["URLCase", "self", "plain"])
export type Mode = typeof Mode.Type

export const Shape = Schema.Union([
  Schema.TaggedStruct("URLBox", { value: U32 }),
  Schema.TaggedStruct("self", {}),
  Schema.TaggedStruct("crate", { value: WitString }),
])
export type Shape = typeof Shape.Type

export const Marks = Schema.Struct({
  URLSeen: WitBool,
  super: WitBool,
})
export type Marks = typeof Marks.Type

export const Strategy = Schema.Struct({
  just: U32,
})
export type Strategy = typeof Strategy.Type

export const Noted = Schema.Struct({
  item: Any,
  mode: Mode,
  shape: Shape,
  marks: Marks,
  strategy: Strategy,
})
export type Noted = typeof Noted.Type

export const Lookup = Schema.Struct({
  state: U32,
  args: WitString,
  asked: U32,
})
export type Lookup = typeof Lookup.Type

export const LookupReply = U32
export type LookupReply = typeof LookupReply.Type

export const facts = {
  "mozaic:naming/noted": Noted,
} as const

export const queries = {
  "mozaic:naming/lookup": { args: Lookup, reply: LookupReply },
} as const
