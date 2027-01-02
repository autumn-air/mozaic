import { readFileSync } from "node:fs"
import path from "node:path"
import { describe, expect, it } from "vitest"
import { childEnv, type Folders, type Found, ownEnv, resolveFolders } from "../src/main/identity.ts"

type Case = {
  readonly name: string
  readonly resolvers: readonly ("window" | "cli")[]
  readonly input: {
    readonly env: NodeJS.ProcessEnv
    readonly home: string
    readonly packaged: boolean
    readonly choice: string | null
    readonly found: Found
  }
  readonly answer: Folders
}

const cases: readonly Case[] = JSON.parse(
  readFileSync(path.join(import.meta.dirname, "../../fixtures/checkout-folders.json"), "utf8"),
)

const mine = cases.filter(({ resolvers }) => resolvers.includes("window"))

const HOME = "/Users/me"
const DEV_DATA = `${HOME}/Library/Application Support/Mozaic Dev`

const INSTALLED = {
  HOME,
  MOZAIC_BIN: "/Applications/Mozaic.app/Contents/Resources/sdk/target/release",
  MOZAIC_SOCKET: `${HOME}/Library/Application Support/Mozaic/mozaicd.sock`,
  MOZAIC_DATA_DIR: `${HOME}/Library/Application Support/Mozaic`,
  MOZAIC_CONFIG_DIR: `${HOME}/.config/mozaic`,
  MOZAIC_CACHE_DIR: `${HOME}/Library/Caches/Mozaic`,
}

const IN_USE = { marked: false, log: true, config: true }

const checkout = (env: NodeJS.ProcessEnv, choice: "shared" | "separate") =>
  resolveFolders({ env, home: HOME, packaged: false, choice, found: IN_USE })

describe("the folders a launcher uses", () => {
  it("has cases to answer", () => {
    expect(mine.length).toBeGreaterThan(0)
  })

  it.each(mine)("$name", ({ input, answer }) => {
    expect(resolveFolders(input)).toEqual(answer)
  })
})

describe("the environment a launcher gives what it starts", () => {
  it("names Mozaic Dev's folders and socket in place of the ones handed down", () => {
    expect(childEnv(INSTALLED, checkout(INSTALLED, "separate"))).toEqual({
      HOME,
      MOZAIC_BIN: INSTALLED.MOZAIC_BIN,
      MOZAIC_SOCKET: `${DEV_DATA}/mozaicd.sock`,
      MOZAIC_DATA_DIR: DEV_DATA,
      MOZAIC_CONFIG_DIR: `${HOME}/.config/mozaic-dev`,
      MOZAIC_CACHE_DIR: `${HOME}/Library/Caches/Mozaic Dev`,
    })
  })

  it("adds only the socket when the folders are shared, so the daemon finds them as it does today", () => {
    expect(childEnv({ HOME, PATH: "/bin" }, checkout({ HOME }, "shared"))).toEqual({
      HOME,
      PATH: "/bin",
      MOZAIC_SOCKET: `${HOME}/Library/Application Support/Mozaic/mozaicd.sock`,
    })
  })

  it("keeps the folders you set, and the socket follows the data folder", () => {
    const env = { MOZAIC_DATA_DIR: "/own/data", MOZAIC_CONFIG_DIR: "/own/config" }
    expect(childEnv(env, checkout(env, "shared"))).toEqual({ ...env, MOZAIC_SOCKET: "/own/data/mozaicd.sock" })
    expect(childEnv(env, checkout(env, "separate"))).toEqual({
      ...env,
      MOZAIC_CACHE_DIR: "/own/data/cache",
      MOZAIC_SOCKET: "/own/data/mozaicd.sock",
    })
  })

  it("leaves the launcher's own environment as it came, so the next window resolves afresh", () => {
    const env = { ...INSTALLED }
    childEnv(env, checkout(env, "separate"))
    expect(env).toEqual(INSTALLED)
    expect(checkout(env, "shared")).toMatchObject({ kind: "shared", data: INSTALLED.MOZAIC_DATA_DIR })
  })

  it("follows an edited choice when the next window resolves from the environment the first one had", () => {
    const env = { HOME }
    childEnv(env, checkout(env, "separate"))
    expect(checkout(env, "shared").name).toBe("Mozaic")
    expect(checkout(env, "separate").name).toBe("Mozaic Dev")
  })
})

describe("the environment a launcher reads for itself", () => {
  it("has no folder that was handed down, and keeps the ones you set", () => {
    const env = { ...INSTALLED, MOZAIC_CONFIG_DIR: "/own/config" }
    const own = ownEnv(env, checkout(env, "separate"))
    expect(own.MOZAIC_DATA_DIR).toBeUndefined()
    expect(own.MOZAIC_CACHE_DIR).toBeUndefined()
    expect(own.MOZAIC_CONFIG_DIR).toBe("/own/config")
  })
})
