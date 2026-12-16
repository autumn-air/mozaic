import { describe, expect, it } from "vitest"
import {
  buildCommand,
  FLOW_LOCK,
  fileInApp,
  flowCommand,
  needsBuild,
  opened,
  parseFlowArgs,
  shotsEnv,
  shotsVariables,
} from "../../scripts/flowPlan.ts"

describe("scripts/flow arguments", () => {
  it("takes one flow file with an optional name and shots folder", () => {
    expect(parseFlowArgs(["app/e2e/tune.e2e.ts", "-g", "most time saved", "--shots", "/tmp/s"])).toEqual({
      file: "app/e2e/tune.e2e.ts",
      grep: "most time saved",
      shots: "/tmp/s",
    })
    expect(parseFlowArgs(["app/e2e/tune.e2e.ts"])).toEqual({ file: "app/e2e/tune.e2e.ts", grep: null, shots: null })
  })

  it("says what is wrong", () => {
    expect(parseFlowArgs([])).toContain("usage")
    expect(parseFlowArgs(["a.e2e.ts", "b.e2e.ts"])).toContain("one flow file")
    expect(parseFlowArgs(["a.ts"])).toContain("isn't a flow file")
    expect(parseFlowArgs(["a.e2e.ts", "-g"])).toContain("needs a value")
    expect(parseFlowArgs(["a.e2e.ts", "--wat"])).toContain("unknown option")
  })

  it("finds the file from the checkout's root or from where you stand", () => {
    const exists = (found: string) => found === "/wt/app/e2e/a.e2e.ts"
    expect(fileInApp("/wt", "/wt", "app/e2e/a.e2e.ts", exists)).toBe("e2e/a.e2e.ts")
    expect(fileInApp("/wt", "/wt/app", "e2e/a.e2e.ts", exists)).toBe("e2e/a.e2e.ts")
    expect(fileInApp("/wt", "/wt/scripts", "app/e2e/a.e2e.ts", exists)).toBe("e2e/a.e2e.ts")
  })
})

describe("scripts/flow commands", () => {
  const flow = { file: "app/e2e/tune.e2e.ts", grep: "most time saved", shots: null }

  it("runs that one file through the machine-wide lock and the clamp, from app", () => {
    expect(flowCommand("/wt", flow, "e2e/tune.e2e.ts")).toEqual({
      argv: [
        "lockf",
        FLOW_LOCK,
        "/wt/scripts/clamp",
        "bun",
        "x",
        "playwright",
        "test",
        "e2e/tune.e2e.ts",
        "-g",
        "most time saved",
      ],
      cwd: "/wt/app",
    })
    expect(FLOW_LOCK).toBe("/tmp/mozaic-ui-flows.lock")
  })

  it("passes a name with spaces or a dollar sign as one argument", () => {
    for (const name of ["most time saved", "costs $5 (or $HOME) a week"]) {
      const { argv } = flowCommand("/wt", { file: "a.e2e.ts", grep: name, shots: null }, "e2e/a.e2e.ts")
      expect(argv.slice(-2)).toEqual(["-g", name])
      expect(argv.filter((each) => each === name)).toHaveLength(1)
    }
    expect(parseFlowArgs(["a.e2e.ts", "-g", "costs $5 a week"])).toMatchObject({ grep: "costs $5 a week" })
  })

  it("builds the window through the heavy queue", () => {
    expect(buildCommand("/wt").argv).toEqual(["/wt/scripts/heavy", "bun", "/wt/app/scripts/build.ts"])
  })

  it("builds when the sources are newer than the build, or there is none", () => {
    expect(needsBuild(10, null)).toBe(true)
    expect(needsBuild(11, 10)).toBe(true)
    expect(needsBuild(10, 10)).toBe(false)
    expect(needsBuild(9, 10)).toBe(false)
  })

  it("passes the shots folder to every shots variable the flow reads", () => {
    const names = shotsVariables([
      'const SHOTS = process.env.TUNE_SHOTS\nprocess.env.SHOTS ?? "x"',
      "process.env.TUNE_SHOTS",
      "process.env.HOME",
    ])
    expect(names).toEqual(["TUNE_SHOTS", "SHOTS"])
    expect(shotsEnv({ ...flow, shots: "/tmp/s" }, names)).toEqual({ TUNE_SHOTS: "/tmp/s", SHOTS: "/tmp/s" })
    expect(shotsEnv(flow, names)).toEqual({})
  })

  it("recognises a window that never opened", () => {
    expect(opened("Error: electronApplication.firstWindow: Timeout 120000ms exceeded")).toBe(false)
    expect(opened("1 failed: expected visible")).toBe(true)
  })
})
