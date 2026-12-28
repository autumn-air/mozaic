import { describe, expect, it } from "vitest"
import { boundProblem, parsedMoment, saidDate, saidFromNow } from "../src/renderer/moment.ts"

const now = new Date(2026, 11, 18, 18, 0)
const at = (month: number, day: number, hour: number, minute = 0, year = 2026) =>
  new Date(year, month - 1, day, hour, minute).getTime()

describe("reading a typed moment", () => {
  it.each([
    ["now", now.getTime()],
    ["in 15 minutes", at(12, 18, 18, 15)],
    ["In 1 hour", at(12, 18, 19)],
    ["in an hour", at(12, 18, 19)],
    ["in 3 days", at(12, 21, 18)],
    ["in 2 weeks", at(1, 1, 18, 0, 2027)],
    ["in 1 month", at(1, 18, 18, 0, 2027)],
    ["Tomorrow 9am", at(12, 19, 9)],
    ["tomorrow", at(12, 19, 9)],
    ["tomorrow at 2:30 pm", at(12, 19, 14, 30)],
    ["today 20:00", at(12, 18, 20)],
    ["Next Monday", at(12, 21, 9)],
    ["next friday", at(12, 25, 9)],
    ["friday", at(12, 18, 9)],
    ["friday 5pm", at(12, 25, 17)],
    ["this saturday", at(12, 19, 9)],
    ["next week", at(12, 21, 9)],
    ["9am", at(12, 19, 9)],
    ["19:30", at(12, 18, 19, 30)],
    ["noon", at(12, 19, 12)],
    ["19 Dec", at(12, 19, 9)],
    ["Dec 19, 14:00", at(12, 19, 14)],
    ["5 January", at(1, 5, 9, 0, 2027)],
    ["2026-12-24 8am", at(12, 24, 8)],
    ["1 Jan 2020", at(1, 1, 9, 0, 2020)],
  ])("reads %s", (typed, moment) => {
    expect(parsedMoment(typed, now)).toBe(moment)
  })

  it.each(["", "soon", "in a bit", "31 Feb", "25:00", "13pm", "9", "19 Decemberish", "next someday", "in -1 days"])(
    "doesn't read %j",
    (typed) => {
      expect(parsedMoment(typed, now)).toBeNull()
    },
  )

  it("says the date and how far it is", () => {
    expect(saidDate(at(12, 19, 9), now)).toBe("Sat 19 Dec, 09:00")
    expect(saidDate(at(1, 5, 9, 0, 2027), now)).toBe("Tue 5 Jan 2027, 09:00")
    expect(saidFromNow(at(12, 19, 9), now)).toBe("in 15 hours")
    expect(saidFromNow(at(12, 18, 17, 59), now)).toBe("1 minute ago")
    expect(saidFromNow(at(12, 23, 18), now)).toBe("in 5 days")
  })

  it("says when a moment is out of bounds", () => {
    expect(boundProblem(at(12, 17, 9), now.getTime(), null, now)).toContain("Too early")
    expect(boundProblem(at(12, 20, 9), null, at(12, 19, 9), now)).toContain("Too late")
    expect(boundProblem(at(12, 19, 9), now.getTime(), at(12, 20, 9), now)).toBeNull()
  })
})
