import fs, {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs"
import os from "node:os"
import path from "node:path"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { settleFolders } from "../src/main/identityFiles.ts"

const CHOICE = ".config/mozaic/checkout-folders"
const SHARED = "Library/Application Support/Mozaic"
const LOG = `${SHARED}/log.sqlite`
const MARK = `${SHARED}/made-by-installed-app`

const KEEPS_ITS_OWN =
  "This checkout keeps its own folders, as Mozaic Dev. To use the installed app's, write shared in ~/.config/mozaic/checkout-folders."
const KEEPS_SHARING =
  "This checkout keeps using your Mozaic folders. To give it its own, write separate in ~/.config/mozaic/checkout-folders."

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

const at = (file: string) => path.join(home, file)

const put = (file: string, text = "") => {
  mkdirSync(path.dirname(at(file)), { recursive: true })
  writeFileSync(at(file), text)
}

const checkout = (env: NodeJS.ProcessEnv = {}) => settleFolders({ HOME: home, ...env }, false)

const installed = (env: NodeJS.ProcessEnv = {}) => settleFolders({ HOME: home, ...env }, true)

const failing = (code: string) => () => {
  throw Object.assign(new Error(`${code}: not this time`), { code })
}

const refuseFolders = () => vi.spyOn(fs, "mkdirSync").mockImplementationOnce(failing("EACCES"))

const lines = () => said.mock.calls.map(([line]) => line)

describe("reading which folders a checkout uses", () => {
  it("follows the choice file in the home it is given", () => {
    put(CHOICE, "separate\n")
    put(LOG)
    expect(checkout()).toMatchObject({
      kind: "separate",
      name: "Mozaic Dev",
      data: at("Library/Application Support/Mozaic Dev"),
    })
    put(CHOICE, "shared\n")
    rmSync(at(LOG))
    expect(checkout()).toMatchObject({ kind: "shared", name: "Mozaic", data: at(SHARED) })
    expect(said).not.toHaveBeenCalled()
  })

  it("finds the home itself when HOME isn't set", () => {
    put(CHOICE, "separate\n")
    vi.spyOn(os, "homedir").mockReturnValue(home)
    expect(settleFolders({}, false).config).toBe(at(".config/mozaic-dev"))
  })

  it.each(["seperate\n", "", "separate\nshared\n"])("says what it chose when the file says %j", (text) => {
    put(CHOICE, text)
    expect(checkout().kind).toBe("separate")
    put(LOG)
    expect(checkout().kind).toBe("shared")
    expect(lines()).toEqual([
      "~/.config/mozaic/checkout-folders should say shared or separate, so Mozaic chose separate.",
      "~/.config/mozaic/checkout-folders should say shared or separate, so Mozaic chose shared.",
    ])
    expect(readFileSync(at(CHOICE), "utf8")).toBe(text)
  })
})

describe("saving which folders a checkout uses", () => {
  it("keeps sharing the data a checkout already has, and touches none of it", () => {
    put(LOG, "months of work")
    put(".config/mozaic/settings.toml", "[app]\n")
    put(".config/mozaic/build-slots", "2\n")
    expect(checkout()).toMatchObject({ kind: "shared", data: at(SHARED), config: at(".config/mozaic") })
    expect(readFileSync(at(CHOICE), "utf8")).toBe("shared\n")
    expect(lines()).toEqual([KEEPS_SHARING])
    expect(readdirSync(at(SHARED))).toEqual(["log.sqlite"])
    expect(readFileSync(at(LOG), "utf8")).toBe("months of work")
    expect(readdirSync(at(".config/mozaic")).sort()).toEqual(["build-slots", "checkout-folders", "settings.toml"])
    expect(readdirSync(at("Library/Application Support"))).toEqual(["Mozaic"])
  })

  it("gives a checkout its own folders on a Mac with no Mozaic", () => {
    expect(checkout()).toMatchObject({ kind: "separate", name: "Mozaic Dev" })
    expect(readFileSync(at(CHOICE), "utf8")).toBe("separate\n")
    expect(lines()).toEqual([KEEPS_ITS_OWN])
    expect(existsSync(at("Library"))).toBe(false)
  })

  it.each(["settings.toml", "extensions/queue/mozaic.toml"])(
    "shares the config folder of someone who sets only a data folder, when it holds %s",
    (file) => {
      const env = { MOZAIC_DATA_DIR: at("own") }
      expect(checkout(env)).toMatchObject({ kind: "separate", config: at(".config/mozaic-dev") })
      put(`.config/mozaic/${file}`)
      expect(checkout(env)).toMatchObject({ kind: "shared", config: at(".config/mozaic") })
    },
  )

  it("saves it once, and follows it when the Mac changes around it", () => {
    checkout()
    put(LOG)
    expect(checkout().kind).toBe("separate")
    expect(readFileSync(at(CHOICE), "utf8")).toBe("separate\n")
    expect(lines()).toEqual([KEEPS_ITS_OWN])
  })

  it("keeps sharing after you install the app", () => {
    put(LOG)
    checkout()
    installed()
    expect(existsSync(at(MARK))).toBe(false)
    expect(checkout().kind).toBe("shared")
  })

  it("takes the other's answer when two launchers decide at once", () => {
    put(LOG)
    put(CHOICE, "separate\n")
    vi.spyOn(fs, "readFileSync").mockImplementationOnce(failing("ENOENT"))
    expect(checkout()).toMatchObject({ kind: "separate", name: "Mozaic Dev" })
    expect(readFileSync(at(CHOICE), "utf8")).toBe("separate\n")
    expect(said).not.toHaveBeenCalled()
  })

  it.each(["MOZAIC_DATA_DIR", "MOZAIC_CONFIG_DIR", "MOZAIC_CACHE_DIR"])(
    "saves nothing and says nothing when you set %s",
    (variable) => {
      checkout({ [variable]: at("own") })
      expect(readdirSync(home)).toEqual([])
      expect(said).not.toHaveBeenCalled()
    },
  )

  it("saves the answer when the folders were only handed down", () => {
    put(LOG)
    put(MARK)
    checkout({
      MOZAIC_BIN: "/Applications/Mozaic.app/Contents/Resources/sdk/target/release",
      MOZAIC_DATA_DIR: at(SHARED),
    })
    expect(readFileSync(at(CHOICE), "utf8")).toBe("separate\n")
  })

  it("goes by the rule and says why when it can't save", () => {
    put(LOG)
    refuseFolders()
    expect(checkout().kind).toBe("shared")
    expect(lines()).toEqual([
      expect.stringMatching(/^Mozaic couldn't write ~\/\.config\/mozaic\/checkout-folders: EACCES/),
    ])
  })

  it("goes by the rule and says what the file should be when a folder is in its place", () => {
    mkdirSync(at(CHOICE), { recursive: true })
    expect(checkout().kind).toBe("separate")
    expect(lines()).toEqual([
      "~/.config/mozaic/checkout-folders should say shared or separate, so Mozaic chose separate.",
    ])
  })
})

describe("an installed app's folders", () => {
  it.each([null, "separate\n", "seperate\n"])("are the shared ones, whatever the file says: %j", (text) => {
    if (text !== null) put(CHOICE, text)
    expect(installed()).toMatchObject({ kind: "shared", data: at(SHARED) })
    expect(existsSync(at(CHOICE))).toBe(text !== null)
    expect(said).not.toHaveBeenCalled()
  })

  it.each([false, true])("are marked as its own before there is a log, with settings or without: %j", (settings) => {
    if (settings) put(".config/mozaic/settings.toml")
    installed()
    expect(readFileSync(at(MARK), "utf8")).toBe("installed\n")
    expect(statSync(at(SHARED)).mode & 0o777).toBe(0o700)
    installed()
    put(LOG)
    expect(checkout().kind).toBe("separate")
  })

  it("aren't marked when they already have a log", () => {
    put(LOG)
    installed()
    expect(readdirSync(at(SHARED))).toEqual(["log.sqlite"])
  })

  it("aren't marked when you gave the app a data folder of its own", () => {
    installed({ MOZAIC_DATA_DIR: at("own") })
    expect(readdirSync(home)).toEqual([])
  })

  it("are used all the same when they can't be marked, and it says why", () => {
    refuseFolders()
    expect(installed().data).toBe(at(SHARED))
    expect(lines()).toEqual([
      expect.stringMatching(
        /^Mozaic couldn't write ~\/Library\/Application Support\/Mozaic\/made-by-installed-app: EACCES/,
      ),
    ])
  })
})
