import { Schema } from "effect"
import { describe, expect, it } from "vitest"
import { SettingChoices, SettingEditor } from "../src/generated/mozaic_ui.ts"
import { alsoOn, choicesFor, editedBy, railsArgs, tabsOf, themeChoicesFor } from "../src/renderer/settingsPage.ts"

describe("an extension's part of Settings", () => {
  it("tells a rail editor each rail's buttons, what its setting keeps for absent ones, and what's hidden", () => {
    const described = new Map([
      ["palette", { title: "Command palette", icon: "bolt" }],
      ["mozaic:attention/inbox", { title: "Inbox", icon: "bell" }],
    ])
    const rails = { left: [], top: ["palette", "mozaic:attention/inbox", "unknown"], right: [] }
    const away = { left: ["me:gone/app"], top: [], right: [] }
    expect(railsArgs(rails, away, ["palette"], described)).toEqual({
      left: { buttons: [], away: ["me:gone/app"] },
      top: {
        buttons: [
          { key: "palette", title: "Command palette", icon: "bolt" },
          { key: "mozaic:attention/inbox", title: "Inbox", icon: "bell" },
        ],
        away: [],
      },
      right: { buttons: [], away: [] },
      hidden: ["palette"],
    })
  })

  it("finds an editor's settings and a row's asked choices by their WIT names", () => {
    const editor = Schema.decodeUnknownSync(SettingEditor)({
      request: "rail-editor",
      settings: ["hidden-apps", "left-rail"],
      rails: true,
    })
    expect([...editedBy(editor)]).toEqual(["hiddenApps", "leftRail"])
    const choices = [
      Schema.decodeUnknownSync(SettingChoices)({ setting: "provider", request: "provider-choices", empty: null }),
    ]
    expect(choicesFor(choices, ["provider"])?.request).toBe("provider-choices")
    expect(choicesFor(choices, ["openFiles", "provider"])).toBeUndefined()
  })
})

const table = (pkg: string, value: object) => ({ pkg, table: JSON.stringify(value) })

describe("Settings' tabs", () => {
  it("are titled and ordered as each extension says, then by name, with Shortcuts and Mozaic last", () => {
    const tabs = tabsOf(
      ["mozaic", "mozaic:web", "mozaic:canvas", "mozaic:attention"],
      [
        table("mozaic:canvas", { title: "Appearance and layout", order: 10 }),
        table("mozaic:attention", { title: "Notifications", order: 40 }),
      ],
    )
    expect(tabs.map(({ title }) => title)).toEqual([
      "Appearance and layout",
      "Notifications",
      "Web",
      "Shortcuts",
      "Mozaic",
    ])
  })

  it("show another extension's setting too where it asks, and never on its own tab twice", () => {
    const tables = [
      table("mozaic:terminal", { setting: "announce-after", on: "mozaic:attention" }),
      table("mozaic:terminal", { setting: "announce-interrupted", on: "mozaic:attention" }),
      table("mozaic:agent", { setting: "announce-after", on: "mozaic:attention" }),
      table("mozaic:attention", { setting: "notify", on: "mozaic:attention" }),
    ]
    expect(alsoOn(tables, "mozaic:attention").map(({ pkg, keys }) => [pkg, [...keys]])).toEqual([
      ["mozaic:terminal", ["announceAfter", "announceInterrupted"]],
      ["mozaic:agent", ["announceAfter"]],
    ])
    expect(alsoOn(tables, "mozaic:terminal")).toEqual([])
  })

  it("offer the installed themes for the theme settings, and following macOS for the main one", () => {
    const theme = (id: string, appearance: "light" | "dark") =>
      ({ id, name: id.toUpperCase(), appearance }) as unknown as Parameters<typeof themeChoicesFor>[0][number]
    const themes = [theme("latte", "light"), theme("mocha", "dark")]
    expect(themeChoicesFor(themes, ["theme"])?.map(({ value, group }) => [value, group])).toEqual([
      ["system", null],
      ["latte", "Light"],
      ["mocha", "Dark"],
    ])
    expect(themeChoicesFor(themes, ["darkTheme"])?.map(({ value }) => value)).toEqual(["latte", "mocha"])
    expect(themeChoicesFor(themes, ["fontSize"])).toBeUndefined()
  })
})
