import type { BrowserWindow, MenuItemConstructorOptions } from "electron"
import type { HelpItem } from "./help.ts"
import { menuTitle } from "./help.ts"
import { type MENU_NAMES, type MenuLists, OPEN_WORKSPACE, THEME } from "./menuLists.ts"
import {
  APP,
  ASKING,
  ASKING_ABOUT,
  CLOSING,
  FINDING,
  GETTING_STARTED,
  GUIDES,
  keysFor,
  type MenuCommand,
  MOVES,
  NEW,
  OPENING,
  PANES,
  RAILS,
  REPORT_ISSUE,
  RESIZING,
  SETUP,
  type Shortcuts,
  SKETCHES,
  SNAPS,
  STEPS,
  THIS_TERMINAL,
  TOGETHER,
  VIEW,
  WORKSPACES,
} from "./shortcuts.ts"

export type MenuState = {
  readonly name: string
  readonly shortcuts: Shortcuts
  readonly lists: MenuLists
  readonly help: readonly HelpItem[]
}

export type MenuActions = {
  readonly run: (command: string) => MenuItemConstructorOptions["click"]
  readonly open: (url: string) => MenuItemConstructorOptions["click"]
}

type Items = readonly MenuItemConstructorOptions[]

const SEPARATOR: MenuItemConstructorOptions = { type: "separator" }

const between = (...groups: readonly Items[]): Items =>
  groups.filter((group) => group.length > 0).flatMap((group, at) => (at === 0 ? group : [SEPARATOR, ...group]))

const section = (heading: string, items: Items): Items =>
  items.length === 0 ? [] : [{ type: "header", label: heading }, ...items]

const accelerator = (keys: string) => (keys === "" ? undefined : keys)

export const menuItems = (
  { shortcuts }: MenuState,
  { run }: MenuActions,
  commands: readonly MenuCommand[],
  off: readonly string[] = [],
): Items =>
  commands.map((each) => ({
    label: each.label,
    accelerator: accelerator(keysFor(each, shortcuts)),
    enabled: !off.includes(each.command),
    click: run(each.command),
  }))

const NOTHING_YET = (what: string): MenuItemConstructorOptions => ({ label: `No ${what} yet`, enabled: false })

const workspaceItems = (state: MenuState, actions: MenuActions): Items =>
  state.lists.workspaces.length === 0
    ? [NOTHING_YET("workspaces")]
    : state.lists.workspaces.slice(0, WORKSPACES.length).flatMap(({ name }, at) => {
        const command = WORKSPACES[at]
        return command === undefined ? [] : menuItems(state, actions, [{ ...command, label: name }])
      })

const openWorkspace = ({ lists }: MenuState, { run }: MenuActions): Items => [
  {
    label: "Open Workspace",
    submenu:
      lists.workspaces.length === 0
        ? [NOTHING_YET("workspaces")]
        : lists.workspaces.map(({ id, name }) => ({ label: name, click: run(`${OPEN_WORKSPACE}${id}`) })),
  },
]

const railItems = (state: MenuState, actions: MenuActions): Items =>
  state.lists.rails.flatMap((name, at) => {
    const command = RAILS[at]
    return command === undefined ? [] : menuItems(state, actions, [{ ...command, label: name }])
  })

const themeItems = ({ lists }: MenuState, { run }: MenuActions): Items => [
  {
    label: "Theme",
    submenu:
      lists.themes.length === 0
        ? [NOTHING_YET("themes")]
        : [{ id: "system", name: "Follow macOS" }, ...lists.themes].map(({ id, name }) => ({
            label: name,
            type: "radio" as const,
            checked: lists.theme === id,
            click: run(`${THEME}${id}`),
          })),
  },
]

const developer: MenuItemConstructorOptions = {
  label: "Developer",
  submenu: [
    { label: "Reload", click: (_, window) => (window as BrowserWindow | undefined)?.webContents.reload() },
    {
      label: "Force Reload",
      click: (_, window) => (window as BrowserWindow | undefined)?.webContents.reloadIgnoringCache(),
    },
    { role: "toggleDevTools" },
  ],
}

const contributed = (state: MenuState, { run }: MenuActions, menu: (typeof MENU_NAMES)[number]): Items =>
  section(
    "From your extensions",
    state.lists.contributed
      .filter(
        (each) =>
          each.menu === menu && !(menu === "help" && state.help.some(({ command }) => command === each.command)),
      )
      .map(({ command, label }) => ({ label: menuTitle(label), click: run(command) })),
  )

const fileMenu = (state: MenuState, actions: MenuActions): Items =>
  between(
    menuItems(state, actions, NEW),
    section("Open", [
      ...menuItems(state, actions, OPENING),
      ...openWorkspace(state, actions),
      ...menuItems(state, actions, SKETCHES),
    ]),
    section("Close", [
      ...menuItems(state, actions, CLOSING),
      { role: "close", label: "Close Window", accelerator: "Shift+CmdOrCtrl+W" },
    ]),
    contributed(state, actions, "file"),
  )

const viewMenu = (state: MenuState, actions: MenuActions): Items =>
  between(
    menuItems(state, actions, PANES),
    section("Sidebar apps", railItems(state, actions)),
    section("Look", [
      ...themeItems(state, actions),
      ...menuItems(state, actions, VIEW),
      { label: "Zoom In", accelerator: "CmdOrCtrl+=", visible: false, click: actions.run("zoom-in") },
      { role: "togglefullscreen" },
    ]),
    section("For extension authors", [developer]),
    contributed(state, actions, "view"),
  )

const goMenu = (state: MenuState, actions: MenuActions): Items =>
  between(
    menuItems(state, actions, FINDING),
    section("Panels", menuItems(state, actions, STEPS)),
    section("Workspaces", workspaceItems(state, actions)),
    contributed(state, actions, "go"),
  )

const agentMenu = (state: MenuState, actions: MenuActions): Items =>
  between(
    menuItems(state, actions, ASKING),
    section("This terminal's agent", menuItems(state, actions, THIS_TERMINAL, state.lists.stoppable ? [] : ["stop"])),
    section("Together", menuItems(state, actions, TOGETHER)),
    section("Setup", menuItems(state, actions, SETUP)),
    contributed(state, actions, "agent"),
  )

const helpMenu = (state: MenuState, actions: MenuActions): Items =>
  between(
    menuItems(state, actions, GETTING_STARTED),
    section(
      "Guides",
      GUIDES.map(({ label, url }) => ({ label, click: actions.open(url) })),
    ),
    section("Ask", [
      ...menuItems(state, actions, ASKING_ABOUT),
      ...state.help.map(({ command, label }) => ({ label: menuTitle(label), click: actions.run(command) })),
    ]),
    [{ label: REPORT_ISSUE.label, click: actions.open(REPORT_ISSUE.url) }],
    contributed(state, actions, "help"),
  )

export const menuTemplate = (state: MenuState, actions: MenuActions): readonly MenuItemConstructorOptions[] => [
  {
    label: state.name,
    submenu: [
      { role: "about" },
      SEPARATOR,
      ...menuItems(state, actions, APP),
      SEPARATOR,
      { role: "services" },
      SEPARATOR,
      { role: "hide" },
      { role: "hideOthers" },
      { role: "unhide" },
      SEPARATOR,
      { role: "quit" },
    ],
  },
  { label: "File", submenu: [...fileMenu(state, actions)] },
  { role: "editMenu" },
  { label: "View", submenu: [...viewMenu(state, actions)] },
  { label: "Go", submenu: [...goMenu(state, actions)] },
  { label: "Agent", submenu: [...agentMenu(state, actions)] },
  {
    role: "windowMenu",
    submenu: [
      { role: "minimize" },
      { role: "zoom" },
      SEPARATOR,
      ...menuItems(state, actions, MOVES),
      SEPARATOR,
      ...menuItems(state, actions, RESIZING),
      SEPARATOR,
      ...menuItems(state, actions, SNAPS),
      SEPARATOR,
      { role: "front" },
    ],
  },
  { role: "help", submenu: [...helpMenu(state, actions)] },
]
