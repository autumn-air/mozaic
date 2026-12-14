import { describe, expect, it } from "vitest"
import { parseSetup, setupCommand } from "../src/main/setup.ts"

const listed = [
  { name: "node 22.1.0", problem: null, fix: null, optional: false },
  {
    name: "Claude Code",
    problem: "isn't installed",
    fix: { run: "curl -fsSL https://claude.ai/install.sh | bash" },
    optional: false,
  },
  { name: "gh signed in", problem: "isn't signed in", fix: { visit: "https://cli.github.com" }, optional: true },
]

describe("what mozaic doctor says about your setup", () => {
  it("reads the checks from the last line that is a list, past what a login shell prints first", () => {
    const said = `Last login: today\nloading things\n${JSON.stringify(listed)}\n`
    expect(parseSetup(said)).toEqual(listed)
  })

  it("takes nothing it can't read", () => {
    expect(parseSetup("")).toBeNull()
    expect(parseSetup("[1]")).toBeNull()
    expect(parseSetup('[{"name":"x","problem":null,"fix":{"run":3},"optional":false}]')).toBeNull()
    expect(parseSetup("[not json")).toBeNull()
  })

  it("asks a login shell, so it sees the PATH a terminal does, quoting the program's place", () => {
    expect(setupCommand("/a b/it's/mozaic")).toBe("'/a b/it'\\''s/mozaic' doctor --setup --json")
  })
})
