import { OptionalField } from "@mozaic/wit-json"
import { Schema } from "effect"
import { SelectionAction } from "../generated/mozaic_ui.ts"
import { SKETCH } from "./kinds.ts"
import type { Tab } from "./settingsPage.ts"

const StandIn = Schema.Struct({
  label: Schema.String,
  detail: OptionalField(Schema.String),
  value: OptionalField(Schema.String),
  kind: OptionalField(Schema.String),
  options: Schema.Array(Schema.String),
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

export const STAND_IN_PKG = "prototype:"

export const standInTabs = (listed: readonly StandIns[]): readonly Tab[] =>
  listed
    .filter(({ settings }) => settings.length > 0)
    .map(({ title, path }) => ({ title, order: Number.MAX_SAFE_INTEGER, pkgs: [`${STAND_IN_PKG}${path}`] }))

export const standInOf = (tab: Tab | undefined, listed: readonly StandIns[]) => {
  const path = tab?.pkgs.find((pkg) => pkg.startsWith(STAND_IN_PKG))?.slice(STAND_IN_PKG.length)
  return path === undefined ? undefined : listed.find((each) => each.path === path)
}
