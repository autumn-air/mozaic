import path from "node:path"
import { expect, test } from "@playwright/test"
import {
  dragCorner,
  EXTENSIONS,
  extensionRow,
  focusedPanel,
  inWindow,
  mouseBack,
  profile,
  REPO,
  removed,
} from "./mozaic.ts"

test("See: an extension's page says what it adds, what it listens to, what others can use, and how to tune it", async () => {
  const you = profile("see")
  try {
    await inWindow(you, async (page) => {
      await page.getByRole("button", { name: "Extensions", exact: true }).click()
      const extensions = await focusedPanel(page, EXTENSIONS)
      await dragCorner(page, extensions, { x: 120, y: 80 })
      await extensions.getByRole("searchbox", { name: "Search extensions" }).fill("agent")
      await expect(extensionRow(extensions, "git")).toHaveCount(0)
      await extensionRow(extensions, "agent").click()
      await expect(extensions.getByRole("heading", { name: "agent", exact: true })).toBeVisible()
      const adds = extensions.getByRole("tabpanel", { name: "What it adds" })
      await expect(adds.getByText("Settings", { exact: true })).toBeVisible()
      await expect(adds.getByRole("heading", { name: "What it listens to" })).toBeVisible()
      await expect(adds.getByText("session-started", { exact: true })).toBeVisible()
      await extensions.getByRole("tab", { name: "What others can use" }).click()
      await expect(
        extensions.getByText("Other extensions can hear its facts, make its requests, and read its queries."),
      ).toBeVisible()
      await mouseBack(page, extensions)
      await expect(extensions.getByRole("heading", { name: "How they fit together" })).toBeVisible()

      const files = page.getByRole("complementary", { name: "Left sidebar" }).getByRole("tree", { name: "Files" })
      await expect(files).toBeAttached({ timeout: 60_000 })
      await page.getByRole("textbox", { name: "Terminal input" }).click()
      await page.keyboard.type(`cd '${REPO}'`)
      await page.keyboard.press("Enter")
      await expect(files.getByRole("treeitem", { name: path.basename(REPO), exact: true })).toBeVisible({
        timeout: 30_000,
      })
      await expect(files.getByRole("treeitem", { name: "extensions", exact: true })).toBeVisible()
    })
  } finally {
    removed(you)
  }
})
