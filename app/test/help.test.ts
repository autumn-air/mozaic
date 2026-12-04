import { describe, expect, it } from "vitest"
import { isHelpItems, menuTitle } from "../src/main/help.ts"

describe("the Help menu", () => {
  it("titles an extension's command as macOS menus do", () => {
    expect(menuTitle("Send feedback…")).toBe("Send Feedback…")
    expect(menuTitle("Report a problem with the window")).toBe("Report a Problem with the Window")
  })

  it("takes only a list of commands and labels from the window", () => {
    expect(isHelpItems([{ command: "command/mozaic:devtools/send-feedback", label: "Send feedback…" }])).toBe(true)
    expect(isHelpItems([{ command: 1, label: "x" }])).toBe(false)
    expect(isHelpItems("x")).toBe(false)
  })
})
