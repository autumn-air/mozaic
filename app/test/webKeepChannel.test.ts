import { readFileSync } from "node:fs"
import { join } from "node:path"
import { describe, expect, it } from "vitest"

const source = (path: string) => readFileSync(join(__dirname, "..", "src", path), "utf8")

const channelsOf = (text: string, pattern: RegExp) => [...text.matchAll(pattern)].map((match) => match[1])

describe("the web-keep message", () => {
  it("is sent one way by the preload, as the main process listens for it", () => {
    const preload = source("preload/preload.ts")
    expect(channelsOf(preload, /ipcRenderer\.send\("(web-keep)"/g)).toEqual(["web-keep"])
    expect(channelsOf(preload, /ipcRenderer\.invoke\("(web-keep)"/g)).toEqual([])
    expect(channelsOf(source("main/main.ts"), /ipcMain\.on\("(web-keep)"/g)).toEqual(["web-keep"])
  })
})
