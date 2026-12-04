import { describe, expect, it } from "vitest"
import { byDate, type Feature, offeredFeatures, unnoticed, unseen, welcomeApp } from "../src/renderer/features.ts"

const feature = (id: string, date: string): Feature => ({ key: id, id, date, area: "Mozaic", title: id, how: "" })

const offered = (pkg: string, table: Record<string, string | null>) => ({ pkg, table: JSON.stringify(table) })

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
  it("lists days newest first and counts what you haven't seen", () => {
    const features = [feature("old", "2026-11-09"), feature("new", "2026-11-12"), feature("newer", "2026-11-12")]
    expect(byDate(features).map(({ date, features }) => [date, features.map(({ id }) => id)])).toEqual([
      ["2026-11-12", ["new", "newer"]],
      ["2026-11-09", ["old"]],
    ])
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
})
