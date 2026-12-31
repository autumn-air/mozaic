import { describe, expect, it } from "vitest"
import { openedByNotification, SHOW_INBOX } from "../src/main/notificationClick.ts"

describe("clicking a notification", () => {
  it("brings the window forward and asks it to show the Inbox", () => {
    const did: string[] = []
    openedByNotification({
      show: () => did.push("show"),
      focus: () => did.push("focus"),
      webContents: { send: (channel: string, command: string) => did.push(`${channel}:${command}`) },
    })
    expect(did).toEqual(["show", "focus", `menu:${SHOW_INBOX}`])
  })
})
