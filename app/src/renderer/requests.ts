import { fieldKey } from "@mozaic/wit-json"
import { Effect, Schema } from "effect"
import { Entry, type SettingChange } from "../generated/mozaic_ui.ts"
import type { Connection } from "./connection.ts"
import { type Offer, undoIn } from "./undo.ts"

export type Answering = { connection: Connection; stream: string }

export const answered = (answering: Answering, type: string, payload: string): Promise<unknown> =>
  Effect.runPromise(answering.connection.ask(answering.stream, type, payload)).then((reply) => {
    const parsed: { _tag: string; value: unknown } = JSON.parse(reply)
    if (parsed._tag === "ok") return parsed.value
    throw new Error(String(parsed.value))
  })

export const argued = (args: string | null, payload: string): string =>
  args === null ? payload : JSON.stringify({ ...JSON.parse(args), ...JSON.parse(payload) })

export const failure = (error: unknown) => (error instanceof Error ? error.message : String(error))

export const requested = (
  answering: Answering,
  type: string,
  payload: string,
  offer?: Offer | null,
): Promise<string | undefined> =>
  answered(answering, type, payload).then((value) => {
    const undo = undoIn(value)
    if (undo !== null) offer?.(undo, answering.stream)
    return undefined
  }, failure)

const decodeEntries = Schema.decodeUnknownSync(Schema.Array(Entry))

export const entriesAnswered = (answering: Answering, type: string): Promise<readonly Entry[]> =>
  answered(answering, type, "{}").then(decodeEntries)

export const settingsSaved = async (
  connection: Connection,
  pkg: string,
  changes: readonly SettingChange[],
): Promise<string | undefined> => {
  try {
    for (const { key, value } of changes)
      await Effect.runPromise(connection.saveSetting(pkg, key.map(fieldKey), JSON.parse(value)))
    return undefined
  } catch (error) {
    return failure(error)
  }
}
