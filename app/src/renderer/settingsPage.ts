import { fieldKey, toJson } from "@mozaic/wit-json"
import { Schema } from "effect"
import {
  type RailButtons,
  Rails as RailsArgs,
  SettingAlso,
  SettingChoices,
  SettingEditor,
  SettingsTab,
  type Theme,
} from "../generated/mozaic_ui.ts"
import type { OfferedContribution } from "../generated/mozaic_window.ts"
import type { Rails, Side } from "./apps.ts"
import { decodedTables } from "./contributions.ts"
import type { DropdownChoice } from "./Dropdown.tsx"
import { extensionName } from "./settingRows.ts"

export const MOZAIC = "mozaic"

export const SHORTCUTS = "shortcuts"

export type Tab = { readonly pkg: string; readonly title: string; readonly order: number }

const LAST = Number.MAX_SAFE_INTEGER

const decodeTab = Schema.decodeUnknownSync(SettingsTab)

const decodeAlso = Schema.decodeUnknownSync(SettingAlso)

export const tabsOf = (pkgs: readonly string[], tables: readonly OfferedContribution[]): readonly Tab[] => {
  const named = new Map(decodedTables(tables, decodeTab).map(({ pkg, value }) => [pkg, value]))
  const tab = (pkg: string): Tab => {
    if (pkg === MOZAIC) return { pkg, title: extensionName(pkg), order: LAST }
    const said = named.get(pkg)
    return { pkg, title: said?.title ?? extensionName(pkg), order: said?.order ?? LAST - 2 }
  }
  return [...pkgs.map(tab), { pkg: SHORTCUTS, title: "Shortcuts", order: LAST - 1 }].sort(
    (one, other) => one.order - other.order || one.title.localeCompare(other.title),
  )
}

export const tabTitle = (tables: readonly OfferedContribution[], pkg: string) =>
  tabsOf([pkg], tables).find((tab) => tab.pkg === pkg)?.title ?? extensionName(pkg)

export type Also = { readonly pkg: string; readonly keys: ReadonlySet<string> }

export const alsoOn = (tables: readonly OfferedContribution[], on: string): readonly Also[] => {
  const shown = new Map<string, Set<string>>()
  for (const { pkg, value } of decodedTables(tables, decodeAlso)) {
    if (value.on !== on || pkg === on) continue
    shown.set(pkg, (shown.get(pkg) ?? new Set()).add(fieldKey(value.setting)))
  }
  return [...shown].map(([pkg, keys]) => ({ pkg, keys }))
}

export type Described = ReadonlyMap<string, { readonly title: string; readonly icon: string }>

export const railsArgs = (rails: Rails, away: Rails, hidden: readonly string[], described: Described): RailsArgs => {
  const on = (side: Side): RailButtons => ({
    buttons: rails[side].flatMap((key) => {
      const known = described.get(key)
      return known ? [{ key, title: known.title, icon: known.icon }] : []
    }),
    away: away[side],
  })
  return { left: on("left"), top: on("top"), right: on("right"), hidden }
}

const encodeRails = Schema.encodeSync(Schema.Struct({ rails: RailsArgs }))

export const railsPayload = (rails: RailsArgs) => toJson(encodeRails({ rails }))

const decodeChoices = Schema.decodeUnknownSync(SettingChoices)

const decodeEditor = Schema.decodeUnknownSync(SettingEditor)

const own =
  <A>(decode: (table: unknown) => A) =>
  (tables: readonly OfferedContribution[], pkg: string): readonly A[] =>
    decodedTables(tables, decode).flatMap(({ pkg: owner, value }) => (owner === pkg ? [value] : []))

export const choicesOf = own(decodeChoices)

export const editorsOf = own(decodeEditor)

export const editedBy = (editor: SettingEditor): ReadonlySet<string> => new Set(editor.settings.map(fieldKey))

export const choicesFor = (choices: readonly SettingChoices[], key: readonly string[]) =>
  key.length === 1 ? choices.find(({ setting }) => fieldKey(setting) === key[0]) : undefined

const THEMED = new Set(["theme", "lightTheme", "darkTheme"])

export const themeChoicesFor = (themes: readonly Theme[], key: readonly string[]) => {
  const [only, ...more] = key
  if (only === undefined || more.length > 0 || !THEMED.has(only)) return undefined
  const listed = themes.map(
    ({ id, name, appearance }): DropdownChoice => ({
      value: id,
      name,
      description: null,
      group: appearance === "dark" ? "Dark" : "Light",
    }),
  )
  const following: DropdownChoice = { value: "system", name: "Follow macOS", description: null, group: null }
  return only === "theme" ? [following, ...listed] : listed
}
