import { Schema } from "effect"
import { S32, WitString } from "@mozaic/wit-json"

export const Started = Schema.Struct({
  command: WitString,
})
export type Started = typeof Started.Type

export const Finished = Schema.Struct({
  exitCode: S32,
})
export type Finished = typeof Finished.Type

export const facts = {
  "fixture:shell/started": Started,
  "fixture:shell/finished": Finished,
} as const
