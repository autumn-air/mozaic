import type { MenuItemConstructorOptions } from "electron"
import { describe, expect, it } from "vitest"
import { isMenuLists, NO_LISTS } from "../src/main/menuLists.ts"
import { type MenuState, menuTemplate } from "../src/main/menus.ts"
import { MENU_COMMANDS } from "../src/main/shortcuts.ts"
import { menuListsOf, paletteStart, settingsPlace } from "../src/renderer/menuCommands.ts"

const ran: string[] = []

const actions = {
  run: (command: string) => () => void ran.push(command),
  open: (url: string) => () => void ran.push(`open ${url}`),
}

const state = (more: Partial<MenuState> = {}): MenuState => ({
  name: "Mozaic",
  shortcuts: {},
  lists: NO_LISTS,
  help: [],
  ...more,
})

const lists = {
  workspaces: [
    { id: "w1", name: "Finance" },
    { id: "w2", name: "Mozaic Development" },
  ],
  rails: ["Files", "Inbox", "Extensions", "Queue"],
  themes: [
    { id: "frappe", name: "Frappé" },
    { id: "latte", name: "Latte" },
  ],
  theme: "latte",
  stoppable: true,
  contributed: [],
}

const menu = (label: string, given: MenuState) => {
  const found = menuTemplate(given, actions).find((each) => each.label === label || each.role === label.toLowerCase())
  if (!found) throw new Error(`no ${label} menu`)
  return found
}

const entries = (item: MenuItemConstructorOptions): readonly MenuItemConstructorOptions[] =>
  Array.isArray(item.submenu) ? item.submenu : []

const shown = (item: MenuItemConstructorOptions) =>
  entries(item).map((each) =>
    each.type === "separator" ? "—" : each.type === "header" ? `# ${each.label}` : (each.label ?? each.role),
  )

const press = (item: MenuItemConstructorOptions | undefined) => {
  if (!item || typeof item.click !== "function") throw new Error("nothing to press")
  item.click(item as never, undefined, {} as never)
}

const pick = (item: MenuItemConstructorOptions, label: string) => {
  const found = entries(item).find((each) => each.label === label)
  if (!found) throw new Error(`no ${label}`)
  return found
}

describe("the File menu", () => {
  it("holds today's, then the workspaces and sketches you open, then the closes", () => {
    expect(shown(menu("File", state({ lists })))).toEqual([
      "New Workspace…",
      "New Workspace from a Template…",
      "New Terminal",
      "New Panel…",
      "—",
      "# Open",
      "Open File…",
      "Open Workspace",
      "Recent Sketches…",
      "—",
      "# Close",
      "Close",
      "Reopen Closed Panel",
      "Close Workspace",
      "Close Window",
    ])
  })

  it("lists the workspaces by name to open, and leaves the list out when there are none", () => {
    const open = pick(menu("File", state({ lists })), "Open Workspace")
    expect(entries(open).map(({ label }) => label)).toEqual(["Finance", "Mozaic Development"])
    const none = pick(menu("File", state()), "Open Workspace")
    expect(entries(none).map(({ label, enabled }) => [label, enabled])).toEqual([["No workspaces yet", false]])
  })

  it("runs each item's command, and gives an item with no keys no accelerator", () => {
    ran.length = 0
    const closing = pick(menu("File", state()), "Close Workspace")
    expect(closing.accelerator).toBeUndefined()
    press(closing)
    const open = pick(menu("File", state({ lists })), "Open Workspace")
    press(entries(open)[1])
    expect(ran).toEqual(["close-workspace", "open-workspace:w2"])
  })
})

describe("the View menu", () => {
  it("holds the sidebars, the sidebar apps by name, the look, then the developer tools", () => {
    expect(shown(menu("View", state({ lists })))).toEqual([
      "Hide or Show Left Sidebar",
      "Hide or Show Right Sidebar",
      "—",
      "# Sidebar apps",
      "Files",
      "Inbox",
      "Extensions",
      "Queue",
      "—",
      "# Look",
      "Theme",
      "Actual Size",
      "Zoom In",
      "Zoom Out",
      "Zoom In",
      "togglefullscreen",
      "—",
      "# For extension authors",
      "Developer",
    ])
  })

  it("keeps the sidebar apps on ⌥⌘1 to ⌥⌘9 in the order they are on the rails", () => {
    const view = menu("View", state({ lists }))
    expect(pick(view, "Inbox").accelerator).toBe("Alt+CmdOrCtrl+2")
    expect(pick(view, "Queue").accelerator).toBe("Alt+CmdOrCtrl+4")
  })

  it("marks the theme in use, with Follow macOS first", () => {
    const theme = pick(menu("View", state({ lists })), "Theme")
    expect(entries(theme).map(({ label, checked }) => [label, checked])).toEqual([
      ["Follow macOS", false],
      ["Frappé", false],
      ["Latte", true],
    ])
  })

  it("keeps Theme where it is, greyed with No themes yet, before the themes arrive", () => {
    const theme = pick(menu("View", state({ lists: { ...lists, themes: [] } })), "Theme")
    expect(entries(theme).map(({ label, enabled }) => [label, enabled])).toEqual([["No themes yet", false]])
  })

  it("folds the developer tools into Developer", () => {
    const developer = pick(menu("View", state({ lists })), "Developer")
    expect(entries(developer).map(({ label, role }) => label ?? role)).toEqual([
      "Reload",
      "Force Reload",
      "toggleDevTools",
    ])
  })

  it("gives Reload and Force Reload no shortcut, and nothing in any menu takes ⌘R or ⇧⌘R", () => {
    const every = (items: readonly MenuItemConstructorOptions[]): MenuItemConstructorOptions[] =>
      items.flatMap((item) => [item, ...every(Array.isArray(item.submenu) ? item.submenu : [])])
    const keys = every(menuTemplate(state({ lists }), actions)).flatMap(({ accelerator }) =>
      typeof accelerator === "string" ? [accelerator.toLowerCase().replace(/\s/g, "")] : [],
    )
    expect(keys).not.toContain("cmdorctrl+r")
    expect(keys).not.toContain("shift+cmdorctrl+r")
    expect(keys).not.toContain("cmdorctrl+shift+r")
    const developer = pick(menu("View", state({ lists })), "Developer")
    for (const label of ["Reload", "Force Reload"]) expect(pick(developer, label).accelerator).toBeUndefined()
  })
})

describe("the Go menu", () => {
  it("leads with Find Anything… on ⌘P, then the panels, then the workspaces by name on ⌘1 to ⌘9", () => {
    const go = menu("Go", state({ lists }))
    expect(shown(go)).toEqual([
      "Find Anything…",
      "Search in Files…",
      "—",
      "# Panels",
      "Next Tab",
      "Previous Tab",
      "Next Panel",
      "Previous Panel",
      "—",
      "# Workspaces",
      "Finance",
      "Mozaic Development",
    ])
    expect(pick(go, "Find Anything…").accelerator).toBe("CmdOrCtrl+P")
    expect(pick(go, "Search in Files…").accelerator).toBe("Shift+CmdOrCtrl+F")
    expect(pick(go, "Mozaic Development").accelerator).toBe("CmdOrCtrl+2")
  })

  it("says so, in one greyed line, when there are no workspaces yet", () => {
    const go = menu("Go", state())
    expect(shown(go).slice(-2)).toEqual(["# Workspaces", "No workspaces yet"])
    expect(pick(go, "No workspaces yet").enabled).toBe(false)
  })

  it("takes the keys you chose", () => {
    const go = menu("Go", state({ lists, shortcuts: { "find-anything": "Alt+CmdOrCtrl+P" } }))
    expect(pick(go, "Find Anything…").accelerator).toBe("Alt+CmdOrCtrl+P")
  })
})

describe("the Agent menu", () => {
  it("asks first, then this terminal's agent, then together, then setup", () => {
    expect(shown(menu("Agent", state()))).toEqual([
      "Ask Your Agent…",
      "New Terminal with Your Agent",
      "—",
      "# This terminal's agent",
      "Send to Agent…",
      "Ask Claude Again",
      "Stop",
      "—",
      "# Together",
      "Start a Thread…",
      "Change It with Your Agent…",
      "—",
      "# Setup",
      "Agent Settings…",
    ])
  })
})

describe("Stop", () => {
  it("owns ⌘., and is on while a Claude is running in the terminal you're in", () => {
    const stop = pick(menu("Agent", state({ lists })), "Stop")
    expect(stop.accelerator).toBe("CmdOrCtrl+.")
    expect(stop.enabled).toBe(true)
  })

  it("is off when nothing is running", () => {
    const stop = pick(menu("Agent", state({ lists: { ...lists, stoppable: false } })), "Stop")
    expect(stop.enabled).toBe(false)
  })
})

describe("the Help menu", () => {
  it("holds getting started, the guides, and asking, then what extensions add", () => {
    const help = menu("Help", state({ help: [{ command: "command/mozaic:devtools/change-it", label: "change it" }] }))
    expect(shown(help)).toEqual([
      "Welcome",
      "What's New",
      "Keyboard Shortcuts",
      "—",
      "# Guides",
      "Mozaic Guide",
      "Extension Guide",
      "—",
      "# Ask",
      "Ask Your Agent About Mozaic…",
      "Change It",
      "—",
      "Report an Issue…",
    ])
  })

  it("opens GitHub's new-issue page for Report an Issue…, filing nothing itself", () => {
    ran.length = 0
    press(pick(menu("Help", state()), "Report an Issue…"))
    expect(ran).toEqual(["open https://github.com/autumn-air/mozaic/issues/new"])
  })

  it("opens the guides in the browser", () => {
    ran.length = 0
    press(pick(menu("Help", state()), "Extension Guide"))
    expect(ran).toEqual(["open https://github.com/autumn-air/mozaic/blob/main/docs/extensions/README.md"])
  })
})

describe("menu commands", () => {
  const commands = MENU_COMMANDS.flatMap(({ commands }) => commands)

  it("have one place each, so a key runs one thing", () => {
    const names = commands.map(({ command }) => command)
    expect(new Set(names).size).toBe(names.length)
  })

  it("give ⌘P to Find Anything… alone", () => {
    expect(commands.filter(({ keys }) => keys === "CmdOrCtrl+P").map(({ command }) => command)).toEqual([
      "find-anything",
    ])
  })

  it("start the palette on the command an item runs", () => {
    expect(paletteStart("ask-again")).toBe("command/mozaic:agent/ask-again")
    expect(paletteStart("new-from-template")).toBe("command/mozaic:workspace/from-template")
    expect(paletteStart("recent-sketches")).toBe("command/mozaic:sketch/recent")
    expect(paletteStart("close")).toBeUndefined()
  })

  it("open Settings at the agent's page or the shortcuts", () => {
    expect(settingsPlace("agent-settings")).toEqual({ tab: "mozaic:agent" })
    expect(settingsPlace("show-shortcuts")).toEqual({ tab: "shortcuts" })
    expect(settingsPlace("close")).toBeUndefined()
  })
})

describe("the lists the window sends", () => {
  it("are what the menu reads, and are checked on the way in", () => {
    const sent = menuListsOf(
      [{ workspace: "w1", name: "Finance" }],
      ["Files"],
      [{ id: "latte", name: "Latte" }],
      "latte",
      true,
      [],
    )
    expect(sent).toEqual({
      workspaces: [{ id: "w1", name: "Finance" }],
      rails: ["Files"],
      themes: [{ id: "latte", name: "Latte" }],
      theme: "latte",
      stoppable: true,
      contributed: [],
    })
    expect(isMenuLists(sent)).toBe(true)
    expect(isMenuLists({ ...sent, rails: [1] })).toBe(false)
    expect(isMenuLists(null)).toBe(false)
  })
})

describe("commands that name a menu", () => {
  const contributed = [
    { menu: "go", command: "command/me.notes/open", label: "Open notes" },
    { menu: "help", command: "command/mozaic:devtools/change-it", label: "Change it" },
    { menu: "help", command: "command/me.notes/tour", label: "Notes tour" },
  ]

  it("are listed at the end of that menu under From your extensions", () => {
    const go = menu("Go", state({ lists: { ...lists, contributed } }))
    expect(shown(go).slice(-2)).toEqual(["# From your extensions", "Open Notes"])
    const run = pick(go, "Open Notes")
    ran.length = 0
    press(run)
    expect(ran).toEqual(["command/me.notes/open"])
  })

  it("show once in Help, not again when a help command already is there", () => {
    const help = menu(
      "Help",
      state({
        lists: { ...lists, contributed },
        help: [{ command: "command/mozaic:devtools/change-it", label: "change it" }],
      }),
    )
    expect(shown(help).filter((label) => label === "Change It")).toHaveLength(1)
    expect(shown(help).at(-1)).toBe("Notes Tour")
  })

  it("leave the menus alone when none name one", () => {
    expect(shown(menu("Go", state({ lists })))).not.toContain("# From your extensions")
  })
})
