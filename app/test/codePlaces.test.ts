// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import { markRange, placeGroups, shownLine } from "../src/renderer/codePlaces.ts"

const place = (path: string, line: number, text = "    greet();", column = 5, end = 10) => ({
  path,
  line,
  column,
  end,
  text,
})

describe("places in code", () => {
  it("group under each file in the order the files first come, named with the folder from home", () => {
    const groups = placeGroups(
      [place("/Users/me/w/main.ts", 2), place("/Users/me/w/main.ts", 9), place("/srv/lib/a.ts", 1)],
      "/Users/me",
    )
    expect(groups.map(({ name, folder, places }) => [name, folder, places.map(({ line }) => line)])).toEqual([
      ["main.ts", "~/w", [2, 9]],
      ["a.ts", "/srv/lib", [1]],
    ])
  })

  it("show a line without its indent and move the marked part with it", () => {
    expect(shownLine(place("/w/a.ts", 1))).toEqual({ text: "greet();", from: 0, to: 5 })
    expect(shownLine(place("/w/a.ts", 1, "let a = greet", 9, 14))).toEqual({ text: "let a = greet", from: 8, to: 13 })
  })

  it("mark the word even when coloring split it across spans", () => {
    const code = document.createElement("code")
    code.innerHTML = '<span class="tok-keyword">let</span> gr<span class="tok-name">eet</span> = 1'
    markRange(code, 4, 9)
    expect([...code.querySelectorAll("mark")].map((mark) => mark.textContent)).toEqual(["gr", "eet"])
    expect(code.textContent).toBe("let greet = 1")
  })

  it("mark nothing when the part is empty", () => {
    const code = document.createElement("code")
    code.textContent = "greet"
    markRange(code, 3, 3)
    expect(code.querySelector("mark")).toBeNull()
  })
})
