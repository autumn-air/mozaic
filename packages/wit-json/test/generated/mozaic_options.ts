import { Schema } from "effect"
import { OptionalField, U32, WitBool, WitString } from "@mozaic/wit-json"

export const MaybeNote = Schema.NullOr(WitString)
export type MaybeNote = typeof MaybeNote.Type

export const Marks = Schema.Struct({
  bold: WitBool,
})
export type Marks = typeof Marks.Type

export const Row = Schema.Struct({
  label: WitString,
  note: OptionalField(WitString),
  aliased: OptionalField(WitString),
  marks: Marks,
})
export type Row = typeof Row.Type

export const Picked = Schema.Union([
  Schema.TaggedStruct("row", Row.fields),
  Schema.TaggedStruct("note", { value: Schema.NullOr(WitString) }),
])
export type Picked = typeof Picked.Type

export const Nested = Schema.Struct({
  notes: Schema.Array(Schema.NullOr(WitString)),
  pair: Schema.Tuple([Schema.NullOr(U32), U32]),
  picked: Picked,
})
export type Nested = typeof Nested.Type

export const RowAdded = Schema.Struct({
  row: Row,
})
export type RowAdded = typeof RowAdded.Type

export const Rows = Schema.Struct({
  after: OptionalField(U32),
  note: OptionalField(WitString),
})
export type Rows = typeof Rows.Type

export const RowsReply = Schema.Array(Row)
export type RowsReply = typeof RowsReply.Type

export const NestedRows = Schema.Struct({})
export type NestedRows = typeof NestedRows.Type

export const NestedRowsReply = Nested
export type NestedRowsReply = typeof NestedRowsReply.Type

export const facts = {
  "mozaic:options/row-added": RowAdded,
} as const

export const queries = {
  "mozaic:options/rows": { args: Rows, reply: RowsReply },
  "mozaic:options/nested-rows": { args: NestedRows, reply: NestedRowsReply },
} as const
