import { describe, expect, it } from "vitest"
import { type Restart, restartDaemon } from "../../scripts/deployDaemon.ts"

const fake = (overrides: Partial<Restart> = {}) => {
  const calls: string[] = []
  let up = true
  const restart: Restart = {
    pidOf: async () => {
      calls.push("pid")
      return 42
    },
    stop: async () => {
      calls.push("stop")
      up = false
      return true
    },
    alive: () => false,
    start: async () => {
      calls.push("start")
      up = true
      return true
    },
    answers: async () => up,
    sleep: async () => {},
    say: () => {},
    ...overrides,
  }
  return { restart, calls }
}

describe("restarting the daemon", () => {
  it("stops the daemon, waits for it to exit, and starts the new one", async () => {
    const { restart, calls } = fake()
    expect(await restartDaemon(restart)).toEqual({ kind: "restarted" })
    expect(calls).toEqual(["pid", "stop", "start"])
  })

  it("waits for the old process to exit, not just for its socket to go", async () => {
    let checks = 0
    const { restart, calls } = fake({
      alive: () => {
        checks += 1
        return checks < 4
      },
    })
    expect(await restartDaemon(restart)).toEqual({ kind: "restarted" })
    expect(checks).toBe(4)
    expect(calls).toEqual(["pid", "stop", "start"])
  })

  it("starts nothing when the window already did", async () => {
    let up = true
    const { restart, calls } = fake({
      stop: async () => {
        up = true
        return true
      },
      answers: async () => up,
    })
    expect(await restartDaemon(restart)).toEqual({ kind: "restarted" })
    expect(calls).toEqual(["pid"])
  })

  it("leaves a daemon that is not running for the next start", async () => {
    const { restart, calls } = fake({ pidOf: async () => null })
    expect(await restartDaemon(restart)).toEqual({ kind: "idle" })
    expect(calls).toEqual([])
  })

  it("says so when the daemon would not stop", async () => {
    const { restart, calls } = fake({ stop: async () => false })
    const result = await restartDaemon(restart)
    expect(result.kind).toBe("failed")
    expect(calls).not.toContain("start")
  })

  it("names the process that would not exit and starts nothing", async () => {
    const { restart, calls } = fake({ alive: () => true })
    const result = await restartDaemon(restart)
    expect(result).toEqual({
      kind: "failed",
      why: "the daemon (process 42) didn't exit, so the new one wasn't started",
    })
    expect(calls).not.toContain("start")
  })

  it("fails when the new daemon cannot be started", async () => {
    const { restart } = fake({ start: async () => false })
    expect((await restartDaemon(restart)).kind).toBe("failed")
  })

  it("fails when the new daemon never answers", async () => {
    const { restart } = fake({
      start: async () => true,
      answers: async () => false,
    })
    expect(await restartDaemon(restart)).toEqual({ kind: "failed", why: "the new daemon didn't start answering" })
  })
})
