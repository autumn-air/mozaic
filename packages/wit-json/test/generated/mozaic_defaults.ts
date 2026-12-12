import { Schema } from "effect"
import { Char, F32, OptionalField, U64, WitBool, WitString } from "@mozaic/wit-json"

export const Label = WitString.pipe(Schema.brand("Label"))
export type Label = typeof Label.Type

export const Marks = Schema.Struct({
  bold: WitBool,
  faint: WitBool,
})
export type Marks = typeof Marks.Type

export const Tone = Schema.Literals(["calm", "loud"])
export type Tone = typeof Tone.Type

export const Shape = Schema.Union([
  Schema.TaggedStruct("dot", {}),
  Schema.TaggedStruct("line", { value: WitString }),
])
export type Shape = typeof Shape.Type

export const Plain = Schema.Struct({
  name: Label,
  count: U64,
  ratio: F32,
  tags: Schema.Array(WitString),
  note: OptionalField(Tone),
  marks: Marks,
})
export type Plain = typeof Plain.Type

export const Nested = Schema.Struct({
  inner: Plain,
  extra: OptionalField(Shape),
})
export type Nested = typeof Nested.Type

export const Mood = Schema.Literals(["plain", "odd"])
export type Mood = typeof Mood.Type

export const Pick = Schema.Union([
  Schema.TaggedStruct("none", {}),
  Schema.TaggedStruct("one", { value: WitString }),
])
export type Pick = typeof Pick.Type

export const Carried = Schema.Union([
  Schema.TaggedStruct("one", { value: WitString }),
  Schema.TaggedStruct("named", { value: WitString }),
])
export type Carried = typeof Carried.Type

export const WithMarkedEnum = Schema.Struct({
  mood: Mood,
})
export type WithMarkedEnum = typeof WithMarkedEnum.Type

export const WithMarkedVariant = Schema.Struct({
  pick: Pick,
  carried: Carried,
})
export type WithMarkedVariant = typeof WithMarkedVariant.Type

export const WithEnum = Schema.Struct({
  tone: Tone,
})
export type WithEnum = typeof WithEnum.Type

export const WithVariant = Schema.Struct({
  shape: Shape,
})
export type WithVariant = typeof WithVariant.Type

export const WithNestedEnum = Schema.Struct({
  inner: WithEnum,
})
export type WithNestedEnum = typeof WithNestedEnum.Type

export const WithChar = Schema.Struct({
  letter: Char,
})
export type WithChar = typeof WithChar.Type

export const WithResult = Schema.Struct({
  outcome: Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })]),
})
export type WithResult = typeof WithResult.Type

export const SendPlain = Schema.Struct({
  value: Plain,
})
export type SendPlain = typeof SendPlain.Type

export const SendPlainReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: Schema.Null })])
export type SendPlainReply = typeof SendPlainReply.Type

export const SendNested = Schema.Struct({
  value: Nested,
})
export type SendNested = typeof SendNested.Type

export const SendNestedReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: Schema.Null })])
export type SendNestedReply = typeof SendNestedReply.Type

export const SendWithEnum = Schema.Struct({
  value: WithEnum,
})
export type SendWithEnum = typeof SendWithEnum.Type

export const SendWithEnumReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: Schema.Null })])
export type SendWithEnumReply = typeof SendWithEnumReply.Type

export const SendWithMarkedEnum = Schema.Struct({
  value: WithMarkedEnum,
})
export type SendWithMarkedEnum = typeof SendWithMarkedEnum.Type

export const SendWithMarkedEnumReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: Schema.Null })])
export type SendWithMarkedEnumReply = typeof SendWithMarkedEnumReply.Type

export const SendWithMarkedVariant = Schema.Struct({
  value: WithMarkedVariant,
})
export type SendWithMarkedVariant = typeof SendWithMarkedVariant.Type

export const SendWithMarkedVariantReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: Schema.Null })])
export type SendWithMarkedVariantReply = typeof SendWithMarkedVariantReply.Type

export const SendWithVariant = Schema.Struct({
  value: WithVariant,
})
export type SendWithVariant = typeof SendWithVariant.Type

export const SendWithVariantReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: Schema.Null })])
export type SendWithVariantReply = typeof SendWithVariantReply.Type

export const SendWithNestedEnum = Schema.Struct({
  value: WithNestedEnum,
})
export type SendWithNestedEnum = typeof SendWithNestedEnum.Type

export const SendWithNestedEnumReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: Schema.Null })])
export type SendWithNestedEnumReply = typeof SendWithNestedEnumReply.Type

export const SendWithChar = Schema.Struct({
  value: WithChar,
})
export type SendWithChar = typeof SendWithChar.Type

export const SendWithCharReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: Schema.Null })])
export type SendWithCharReply = typeof SendWithCharReply.Type

export const SendWithResult = Schema.Struct({
  value: WithResult,
})
export type SendWithResult = typeof SendWithResult.Type

export const SendWithResultReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: Schema.Null })])
export type SendWithResultReply = typeof SendWithResultReply.Type

export const requests = {
  "mozaic:defaults/send-plain": { payload: SendPlain, reply: SendPlainReply },
  "mozaic:defaults/send-nested": { payload: SendNested, reply: SendNestedReply },
  "mozaic:defaults/send-with-enum": { payload: SendWithEnum, reply: SendWithEnumReply },
  "mozaic:defaults/send-with-marked-enum": { payload: SendWithMarkedEnum, reply: SendWithMarkedEnumReply },
  "mozaic:defaults/send-with-marked-variant": { payload: SendWithMarkedVariant, reply: SendWithMarkedVariantReply },
  "mozaic:defaults/send-with-variant": { payload: SendWithVariant, reply: SendWithVariantReply },
  "mozaic:defaults/send-with-nested-enum": { payload: SendWithNestedEnum, reply: SendWithNestedEnumReply },
  "mozaic:defaults/send-with-char": { payload: SendWithChar, reply: SendWithCharReply },
  "mozaic:defaults/send-with-result": { payload: SendWithResult, reply: SendWithResultReply },
} as const
