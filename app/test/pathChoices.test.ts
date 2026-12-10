import { describe, expect, it } from "vitest"
import { pathChoices, remembered } from "../src/renderer/pathChoices.ts"

describe("the paths a path setting offers", () => {
  it("are the ones used lately, then for a folder the folders your workspaces hold, each once", () => {
    expect(pathChoices(["/work/api", "/work/old"], ["/work/api", "/work/web", "/work/web"], "folder-path")).toEqual([
      { value: "/work/api", name: "/work/api", description: null, group: "Recent" },
      { value: "/work/old", name: "/work/old", description: null, group: "Recent" },
      { value: "/work/web", name: "/work/web", description: null, group: "Workspace folders" },
    ])
  })

  it("leave out workspace folders for a file", () => {
    expect(pathChoices(["/notes.md"], ["/work/web"], "file-path").map(({ value }) => value)).toEqual(["/notes.md"])
  })
})

describe("the paths kept as recent", () => {
  it("put the newest first, once, and keep ten", () => {
    const ten = Array.from({ length: 10 }, (_, at) => `/p${at}`)
    expect(remembered(ten, "/p3")).toEqual(["/p3", ...ten.filter((path) => path !== "/p3")])
    expect(remembered(ten, "/new")).toEqual(["/new", ...ten.slice(0, 9)])
    expect(remembered(ten, "  ")).toBe(ten)
  })
})
