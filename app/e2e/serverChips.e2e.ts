import { test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { serverChips, stopServers } from "./serverChips.ts"

test("Server chips: one server is its own chip, two or more are one chip that lists each with Stop", async () => {
  const you = profile("srv")
  try {
    await inWindow(you, (page) => serverChips(page))
  } finally {
    stopServers()
    removed(you)
  }
})
