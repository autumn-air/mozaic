import { describe, expect, it } from "vitest"
import { actionName, ask, CANCEL, confirmed, questionParts } from "../src/renderer/alerts.ts"

describe("an alert", () => {
  it("splits a question into its title and what happens, and names the button for the action", () => {
    expect(questionParts("Reset git to the shipped version? Your copy moves to the Trash.")).toEqual({
      title: "Reset git to the shipped version?",
      detail: "Your copy moves to the Trash.",
    })
    expect(questionParts("Close it?")).toEqual({ title: "Close it?", detail: null })
    expect(actionName("Reset git…")).toBe("Reset git")
    expect(actionName("Close")).toBe("Close")
  })

  it("answers a newer question by cancelling the one before", async () => {
    const first = ask({ title: "One?", detail: null, choices: [{ label: "Yes", value: "yes" }] })
    const second = confirmed("Two?", null, "Close")
    expect(await first).toBe(CANCEL)
    void ask({ title: "Three?", detail: null, choices: [] })
    expect(await second).toBe(false)
  })
})
