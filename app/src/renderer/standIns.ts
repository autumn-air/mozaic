import { Schema } from "effect"
import { SelectionAction } from "../generated/mozaic_ui.ts"
import { SKETCH } from "./kinds.ts"

const StandIn = Schema.Struct({
  label: Schema.String,
  detail: Schema.NullOr(Schema.String),
  value: Schema.NullOr(Schema.String),
})

export const StandIns = Schema.Struct({
  path: Schema.String,
  title: Schema.String,
  palette: Schema.Array(StandIn),
  selection: Schema.Array(StandIn),
  settings: Schema.Array(StandIn),
})
export type StandIns = typeof StandIns.Type

export const decodeStandIns = Schema.decodeUnknownSync(Schema.fromJsonString(Schema.Array(StandIns)))

const decodeSelectionAction = Schema.decodeUnknownSync(SelectionAction)

export const PROTOTYPE = "Prototype"

export const standInSelectionActions = (listed: readonly StandIns[]) =>
  listed.flatMap(({ title, selection }) =>
    selection.map((entry) => ({
      pkg: SKETCH,
      value: decodeSelectionAction({
        label: entry.label,
        description: `${PROTOTYPE} · ${entry.detail ?? title}`,
        request: "stand-in-action",
        group: PROTOTYPE,
        bare: true,
      }),
    })),
  )
