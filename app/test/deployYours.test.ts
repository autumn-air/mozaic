import { chmodSync, mkdirSync, writeFileSync } from "node:fs"
import path from "node:path"
import { describe, expect, it } from "vitest"
import { buildYours, listYours, yoursDirectory } from "../../scripts/deployYours.ts"
import { scratch } from "./fakeDaemon.ts"

describe("building your own extensions after a deploy", () => {
  it("looks for them in the config folder it is given", () => {
    const { dir } = scratch()
    mkdirSync(path.join(dir, "extensions/notes"), { recursive: true })
    writeFileSync(path.join(dir, "extensions/notes/mozaic.toml"), "")
    expect(listYours(yoursDirectory(dir)).map(({ name }) => name)).toEqual(["notes"])
  })

  it("builds each with the environment it is given and this checkout's SDK", () => {
    const { dir } = scratch()
    const mozaic = path.join(dir, "mozaic")
    writeFileSync(mozaic, '#!/bin/sh\necho "$1 $2 in $MOZAIC_CONFIG_DIR with $MOZAIC_SDK"\n')
    chmodSync(mozaic, 0o755)
    const env = { PATH: process.env.PATH, MOZAIC_HEAVY_HELD: "1", MOZAIC_CONFIG_DIR: "/dev" }
    expect(buildYours(mozaic, "/repo", "/yours/notes", env)).toEqual({
      succeeded: true,
      said: "build /yours/notes in /dev with /repo",
    })
  })
})
