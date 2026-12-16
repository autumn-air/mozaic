import { describe, expect, it } from "vitest"
import { isPlain, plainLine } from "../src/renderer/plainErrors.ts"

describe("the plain line over a raw error", () => {
  it("names the common failures in plain words", () => {
    expect(plainLine("failed to create workspace: name taken")).toBe("Couldn't make the workspace")
    expect(plainLine("mozaic:terminal stopped: ran out of fuel")).toBe("The terminal extension stopped")
    expect(plainLine("ENOENT: no such file or directory, open '/tmp/x'")).toBe("Couldn't find that file or folder")
    expect(plainLine("EACCES: permission denied, mkdir '/x'")).toBe("Mozaic isn't allowed to do that")
    expect(plainLine("request timed out after 30s")).toBe("That took too long")
    expect(plainLine("wasm trap: unreachable executed")).toBe("An extension ran into trouble")
    expect(plainLine("connection closed before reply")).toBe("Lost touch with Mozaic's background process")
  })

  it("closes a workspace as its own failure", () => {
    expect(plainLine("couldn't close workspace w1: busy")).toBe("Couldn't close the workspace")
  })

  it("falls back to the action's label, then to a general line", () => {
    expect(plainLine('weird: {"code": 7}', "Make PR")).toBe("Make PR didn't work")
    expect(plainLine('weird: {"code": 7}')).toBe("That didn't work")
  })

  it("keeps a short plain sentence as it is", () => {
    expect(plainLine("That thread isn't open in any panel", "Open")).toBe("That thread isn't open in any panel")
    expect(isPlain("That thread isn't open in any panel")).toBe(true)
    expect(isPlain("failed to create workspace: name taken")).toBe(false)
  })

  it("drops a leading Error: before it reads", () => {
    expect(plainLine("Error: Mozaic doesn't know how to do that")).toBe("Mozaic doesn't know how to do that")
  })
})
