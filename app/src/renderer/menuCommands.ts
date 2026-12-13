import type { MenuLists } from "../main/menuLists.ts"
import type { SettingsPlace } from "./atoms.ts"
import { commandKey } from "./commands.ts"
import { AGENT, SKETCH, WORKSPACE } from "./kinds.ts"
import { SHORTCUTS } from "./settingsPage.ts"

const DEVTOOLS = "mozaic:devtools"

const STARTS: Readonly<Record<string, string>> = {
  "new-from-template": commandKey(WORKSPACE, "from-template"),
  "recent-sketches": commandKey(SKETCH, "recent"),
  "send-to-agent": commandKey(AGENT, "send-to-agent"),
  "ask-again": commandKey(AGENT, "ask-again"),
  "change-it": commandKey(DEVTOOLS, "change-it"),
}

export const paletteStart = (command: string): string | undefined => STARTS[command]

const PLACES: Readonly<Record<string, SettingsPlace>> = {
  "agent-settings": { tab: AGENT },
  "show-shortcuts": { tab: SHORTCUTS },
}

export const settingsPlace = (command: string): SettingsPlace | undefined => PLACES[command]

export const ABOUT_MOZAIC = "I have a question about Mozaic: "

type Named = { readonly workspace: string; readonly name: string }

type Themed = { readonly id: string; readonly name: string }

export const menuListsOf = (
  workspaces: readonly Named[],
  rails: readonly string[],
  themes: readonly Themed[],
  theme: string,
  stoppable: boolean,
  contributed: MenuLists["contributed"],
): MenuLists => ({
  workspaces: workspaces.map(({ workspace, name }) => ({ id: workspace, name })),
  rails,
  themes: themes.map(({ id, name }) => ({ id, name })),
  theme,
  stoppable,
  contributed,
})
