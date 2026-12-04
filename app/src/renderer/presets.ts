import { Schema } from "effect"
import { Preset } from "../generated/mozaic_ui.ts"
import type { OfferedContribution } from "../generated/mozaic_window.ts"
import { at } from "./settingRows.ts"

export type Offered = { readonly pkg: string; readonly preset: Preset }

const decodePreset = Schema.decodeUnknownSync(Preset)

export const offeredPresets = (offered: readonly OfferedContribution[]): readonly Offered[] =>
  offered.flatMap(({ pkg, table }) => {
    try {
      return [{ pkg, preset: decodePreset(JSON.parse(table)) }]
    } catch {
      return []
    }
  })

export const presetsOf = (presets: readonly Offered[], pkg: string): readonly Preset[] =>
  presets.filter((offered) => offered.pkg === pkg).map(({ preset }) => preset)

const valueAt = (values: unknown, key: readonly string[]): unknown =>
  key.reduce<unknown>((within, part) => at(within, part), values)

const sameJson = (one: unknown, other: string) => {
  try {
    return JSON.stringify(one) === JSON.stringify(JSON.parse(other))
  } catch {
    return false
  }
}

export const inEffect = (preset: Preset, values: unknown) =>
  preset.settings.length > 0 && preset.settings.every(({ key, value }) => sameJson(valueAt(values, key), value))
