import { test } from "@playwright/test"
import { moveGroup } from "./moveGroup.ts"
import { inWindow, profile, removed } from "./mozaic.ts"

test("Move to New Workspace: a group of two terminals moves to a workspace of its own and its shells keep running", async () => {
  const you = profile("move-group")
  try {
    await inWindow(you, (page) => moveGroup(page, "/tmp/move-group-shots"))
  } finally {
    removed(you)
  }
})
