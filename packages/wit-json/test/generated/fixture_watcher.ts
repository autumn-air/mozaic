import { Schema } from "effect"
import { WitString } from "@mozaic/wit-json"

export const Noted = Schema.Struct({
  text: WitString,
})
export type Noted = typeof Noted.Type

export const Note = Schema.Struct({
  text: WitString,
})
export type Note = typeof Note.Type

export const NoteReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type NoteReply = typeof NoteReply.Type

export const facts = {
  "fixture:watcher/noted": Noted,
} as const

export const requests = {
  "fixture:watcher/note": { payload: Note, reply: NoteReply },
} as const
