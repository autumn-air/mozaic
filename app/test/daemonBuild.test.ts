import { describe, expect, it } from "vitest"
import { binaryFor, parseDaemonBuild } from "../src/main/daemonBuild.ts"

const at = { debug: "/t/debug/mozaicd", release: "/t/release/mozaicd" }
const pick = (build: Parameters<typeof binaryFor>[0]["build"], releaseBuilt: boolean, restarting: boolean) =>
  binaryFor({ ...at, build, releaseBuilt, restarting })

describe("the daemon build setting", () => {
  it("is debug when the settings say nothing, name something else, or can't be read", () => {
    expect(parseDaemonBuild("")).toBe("debug")
    expect(parseDaemonBuild('[extensions."mozaic:devtools"]\ncheckout = "/x"\n')).toBe("debug")
    expect(parseDaemonBuild('[extensions."mozaic:devtools"]\ndaemon-build = "fastest"\n')).toBe("debug")
  })

  it("reads the three values from the devtools table only", () => {
    const text = (build: string, other = "") =>
      `${other}[extensions."mozaic:devtools"]\ncheckout = "/x"\ndaemon-build = "${build}"\n\n[extensions."mozaic:file"]\ndaemon-build = "release"\n`
    expect(parseDaemonBuild(text("release"))).toBe("release")
    expect(parseDaemonBuild(text("debug-then-release", 'theme = "x"\n\n'))).toBe("debug-then-release")
    expect(parseDaemonBuild(text("debug"))).toBe("debug")
    expect(parseDaemonBuild('[extensions."mozaic:file"]\ndaemon-build = "release"\n')).toBe("debug")
  })
})

describe("which daemon binary the window launches", () => {
  it("runs debug when the setting is debug, built release or not", () => {
    expect(pick("debug", true, true)).toBe(at.debug)
    expect(pick("debug", false, true)).toBe(at.debug)
  })

  it("runs release as soon as it exists when the setting is release, and debug until then", () => {
    expect(pick("release", true, false)).toBe(at.release)
    expect(pick("release", false, false)).toBe(at.debug)
  })

  it("keeps debug running for debug then release, and switches only when the daemon restarts", () => {
    expect(pick("debug-then-release", true, false)).toBe(at.debug)
    expect(pick("debug-then-release", true, true)).toBe(at.release)
    expect(pick("debug-then-release", false, true)).toBe(at.debug)
  })
})
