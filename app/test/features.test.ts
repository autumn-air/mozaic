import { describe, expect, it } from "vitest"
import {
  byWhen,
  EARLIER_SHOWN,
  type Feature,
  offeredFeatures,
  shownEarlier,
  unnoticed,
  unseen,
  welcomeApp,
  withoutHidden,
} from "../src/renderer/features.ts"

const feature = (id: string, date: string): Feature => ({ key: id, id, date, area: "Mozaic", title: id, how: "" })

const offered = (pkg: string, table: Record<string, string | boolean | null>) => ({ pkg, table: JSON.stringify(table) })

const section = (pkg: string, id: string) => ({
  pkg,
  section: id,
  title: id,
  icon: "",
  query: "",
  strm: pkg,
  opens: "sidebar" as const,
  badge: null,
  status: null,
  rail: null,
  here: false,
})

describe("what's new", () => {
  it("counts what you haven't seen", () => {
    const features = [feature("old", "2026-11-09"), feature("new", "2026-11-12"), feature("newer", "2026-11-12")]
    expect(unseen(features, new Set(["new"])).map(({ id }) => id)).toEqual(["old", "newer"])
  })

  it("badges only what's arrived since you last opened it, while its dots stay until you've tried them", () => {
    const features = [feature("tried", "2026-11-20"), feature("looked", "2026-11-21"), feature("arrived", "2026-11-23")]
    const seen = new Set(["tried"])
    expect(unseen(features, seen).map(({ id }) => id)).toEqual(["looked", "arrived"])
    expect(unnoticed(features, seen, "", new Set(["tried", "looked"])).map(({ id }) => id)).toEqual(["arrived"])
    expect(unnoticed(features, seen, "", new Set(features.map(({ key }) => key)))).toEqual([])
  })

  it("sends the Welcome guide's last step to the app a feature marks for it", () => {
    const marked = { ...feature("extensions-app", "2026-11-16"), app: "mozaic:catalog/extensions", welcome: true }
    expect(welcomeApp([feature("other", "2026-11-16"), marked])).toBe("mozaic:catalog/extensions")
    expect(welcomeApp([feature("other", "2026-11-16")])).toBeNull()
  })

  it("counts nothing from before the day you started as new", () => {
    const features = [feature("old", "2026-11-09"), feature("same", "2026-11-12"), feature("later", "2026-11-13")]
    expect(unseen(features, new Set(), "2026-11-12").map(({ id }) => id)).toEqual(["later"])
  })

  it("takes each extension's [[feature]] tables, named by the extension, opening its own app or one of Mozaic's", () => {
    const features = offeredFeatures(
      [
        offered("mozaic:catalog", {
          id: "app",
          date: "2026-11-16",
          title: "Extensions",
          how: "Look",
          app: "extensions",
          settings: null,
        }),
        offered("mozaic:file", {
          id: "files",
          date: "2026-11-12",
          title: "Files",
          how: "Open",
          app: "files",
          settings: null,
        }),
        offered("me:broken", { id: "x" }),
      ],
      [section("mozaic:catalog", "extensions")],
    )
    expect(features.map(({ key, area, app }) => [key, area, app])).toEqual([
      ["mozaic:catalog/app", "catalog", "mozaic:catalog/extensions"],
      ["mozaic:file/files", "file", "files"],
    ])
  })

  it("still counts a feature seen under the id it had before it moved into its extension", () => {
    const [moved] = offeredFeatures(
      [
        offered("mozaic:git", {
          id: "git-chip",
          date: "2026-11-12",
          title: "Branches",
          how: "",
          app: null,
          settings: null,
        }),
      ],
      [],
    )
    if (!moved) throw new Error("the feature decodes")
    expect(unseen([moved], new Set(["git-chip"]))).toEqual([])
  })

  it("groups what you can try into today, this week, and earlier, newest first, with developer entries apart", () => {
    const features = [
      feature("old", "2026-11-20"),
      feature("week", "2026-11-30"),
      feature("edge", "2026-11-28"),
      feature("today", "2026-12-05"),
      feature("yesterday", "2026-12-04"),
      { ...feature("deploys", "2026-12-05"), developer: true },
      { ...feature("tool", "2026-11-01"), developer: true },
    ]
    const ids = (list: readonly Feature[]) => list.map(({ id }) => id)
    const when = byWhen(features, "2026-12-05")
    expect(ids(when.today)).toEqual(["today"])
    expect(ids(when.week)).toEqual(["yesterday", "week"])
    expect(ids(when.earlier)).toEqual(["edge", "old"])
    expect(ids(when.developers)).toEqual(["deploys", "tool"])
  })

  it("takes an ask-your-agent prompt and a developer mark from a [[feature]] table", () => {
    const [made] = offeredFeatures(
      [
        offered("mozaic:agent", {
          id: "claudes",
          date: "2026-12-04",
          title: "Claudes",
          how: "Run it",
          developer: true,
          ask: "run mozaic claudes",
        }),
      ],
      [],
    )
    expect(made?.ask).toBe("run mozaic claudes")
  })
})

describe("the Earlier list", () => {
  const listed = Array.from({ length: 25 }, (_, at) => at)

  it("shows the newest few until you ask for the rest", () => {
    expect(shownEarlier(listed, false)).toEqual({ shown: listed.slice(0, EARLIER_SHOWN), hidden: 25 - EARLIER_SHOWN })
  })

  it("shows every entry once opened, or when there are only a few", () => {
    expect(shownEarlier(listed, true)).toEqual({ shown: listed, hidden: 0 })
    expect(shownEarlier(listed.slice(0, 4), false)).toEqual({ shown: listed.slice(0, 4), hidden: 0 })
  })
})

describe("hidden What's new entries", () => {
  it("leave the list, and the rest stay in order", () => {
    const listed = ["a", "b", "c"].map((key) => ({ key }))
    expect(withoutHidden(listed, new Set(["b"]))).toEqual([{ key: "a" }, { key: "c" }])
    expect(withoutHidden(listed, new Set())).toEqual(listed)
  })
})
