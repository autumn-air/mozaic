import { describe, expect, it } from "vitest"
import { itemsIn, merged } from "../src/renderer/places.ts"

const WHERE = "mozaic:terminal/prompt.where"

const item = (pkg: string, place: string, query: string, order: number | null) => ({
  pkg,
  table: JSON.stringify({ place, query, order }),
})

describe("places", () => {
  it("hold the items extensions put in them, lowest order first, with unordered ones last", () => {
    const offered = [
      item("mozaic:git", WHERE, "current-branch", 30),
      item("me:notes", WHERE, "note", null),
      item("mozaic:terminal", WHERE, "folder", 20),
      item("mozaic:terminal", "mozaic:terminal/prompt.status", "running", 10),
      { pkg: "me:broken", table: "{}" },
    ]
    expect(itemsIn(offered, WHERE).map(({ pkg, query }) => `${pkg}/${query}`)).toEqual([
      "mozaic:terminal/folder",
      "mozaic:git/current-branch",
      "me:notes/note",
    ])
  })

  it("put the text an entry asked for into its request's payload", () => {
    expect(JSON.parse(merged(JSON.stringify({ create: true }), "name", "fix-it"))).toEqual({
      create: true,
      name: "fix-it",
    })
  })
})
