import { describe, expect, it } from "vitest"
import { ALARM_AT, barTone, filled, WARN_AT } from "../src/renderer/bar.ts"

const at = (percent: number, warnAt: number | null = null, alarmAt: number | null = null) =>
  barTone({ percent, warnAt, alarmAt, tone: null })

describe("a bar", () => {
  it("warns from 75 and alarms from 90 unless it says otherwise", () => {
    expect([WARN_AT, ALARM_AT]).toEqual([75, 90])
    expect([at(0), at(74), at(75), at(89), at(90), at(100)]).toEqual(["ok", "ok", "warn", "warn", "bad", "bad"])
  })

  it("takes the levels it names", () => {
    expect([at(40, 50, 80), at(50, 50, 80), at(80, 50, 80)]).toEqual(["ok", "warn", "bad"])
    expect(at(60, 50)).toBe("warn")
    expect(at(95, null, 99)).toBe("warn")
  })

  it("takes its color from the extension when it says one", () => {
    expect(barTone({ percent: 95, warnAt: null, alarmAt: null, tone: "ok" })).toBe("ok")
    expect(barTone({ percent: 10, warnAt: null, alarmAt: null, tone: "bad" })).toBe("bad")
  })

  it("never fills past its track", () => {
    expect([filled(-5), filled(42), filled(130)]).toEqual([0, 42, 100])
  })
})
