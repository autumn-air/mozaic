import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import os from "node:os"
import path from "node:path"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { settleFolders } from "../src/main/identityFiles.ts"

describe("reading which folders a checkout uses", () => {
  let home = ""
  const said = vi.fn()

  beforeEach(() => {
    home = mkdtempSync(path.join(os.tmpdir(), "mozaic-home-"))
    vi.spyOn(console, "error").mockImplementation(said)
  })

  afterEach(() => {
    vi.restoreAllMocks()
    said.mockReset()
    rmSync(home, { recursive: true })
  })

  const choose = (text: string) => {
    mkdirSync(path.join(home, ".config/mozaic"), { recursive: true })
    writeFileSync(path.join(home, ".config/mozaic/checkout-folders"), text)
  }

  it("follows the choice file in the home it is given", () => {
    choose("separate\n")
    expect(settleFolders({ HOME: home }, false)).toMatchObject({
      kind: "separate",
      name: "Mozaic Dev",
      data: path.join(home, "Library/Application Support/Mozaic Dev"),
    })
    choose("shared\n")
    expect(settleFolders({ HOME: home }, false)).toMatchObject({
      kind: "shared",
      name: "Mozaic",
      data: path.join(home, "Library/Application Support/Mozaic"),
    })
    expect(said).not.toHaveBeenCalled()
  })

  it("finds the home itself when HOME isn't set", () => {
    choose("separate\n")
    vi.spyOn(os, "homedir").mockReturnValue(home)
    expect(settleFolders({}, false).config).toBe(path.join(home, ".config/mozaic-dev"))
  })

  it("shares the folders when there is no choice file, says nothing, and writes nothing", () => {
    expect(settleFolders({ HOME: home }, false)).toMatchObject({ kind: "shared", record: null })
    expect(said).not.toHaveBeenCalled()
    expect(readdirSync(home)).toEqual([])
  })

  it.each(["seperate\n", "", "separate\nshared\n"])("says what it chose when the file says %j", (text) => {
    choose(text)
    expect(settleFolders({ HOME: home }, false).kind).toBe("shared")
    expect(said.mock.calls).toEqual([
      ["~/.config/mozaic/checkout-folders should say shared or separate, so Mozaic chose shared."],
    ])
  })

  it("leaves the file alone in an installed app, whatever it says", () => {
    choose("separate\n")
    expect(settleFolders({ HOME: home }, true).kind).toBe("shared")
    choose("seperate\n")
    expect(settleFolders({ HOME: home }, true).kind).toBe("shared")
    expect(said).not.toHaveBeenCalled()
    expect(existsSync(path.join(home, "Library"))).toBe(false)
  })
})
