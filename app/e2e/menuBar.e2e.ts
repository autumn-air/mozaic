import type { ElectronApplication } from "@playwright/test"
import { expect, test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { tool } from "./tools.ts"

const press = (app: ElectronApplication, path: readonly string[]) =>
  app.evaluate(({ BrowserWindow, Menu }, labels) => {
    let items = Menu.getApplicationMenu()?.items ?? []
    let found: Electron.MenuItem | undefined
    for (const label of labels) {
      found = items.find((item) => item.label === label)
      items = found?.submenu?.items ?? []
    }
    if (!found) throw new Error(`no ${labels.join(" > ")}`)
    found.click(undefined, BrowserWindow.getAllWindows()[0])
  }, path)

const labelsIn = (app: ElectronApplication, menu: string) =>
  app.evaluate(
    ({ Menu }, name) =>
      Menu.getApplicationMenu()
        ?.items.find((item) => item.label === name)
        ?.submenu?.items.map((item) => item.label) ?? [],
    menu,
  )

const enabled = (app: ElectronApplication, menu: string, label: string) =>
  app.evaluate(
    ({ Menu }, [name, item]) =>
      Menu.getApplicationMenu()
        ?.items.find((each) => each.label === name)
        ?.submenu?.items.find((each) => each.label === item)?.enabled,
    [menu, label],
  )

test("the menu bar's items run what the window does: Find Anything…, a workspace by name, Close Workspace", async () => {
  const you = profile("menu-bar")
  try {
    await inWindow(you, async (page, app) => {
      await expect(page.locator(".canvas")).toBeVisible()
      expect(await enabled(app, "Agent", "Stop")).toBe(false)
      await tool(you, "acts", "workspace_create_workspace", { name: "Second" })

      await expect.poll(() => labelsIn(app, "Go")).toContain("Second")
      await expect.poll(() => labelsIn(app, "File")).toContain("Open Workspace")

      const field = page.getByPlaceholder(/^Type a command/)
      await press(app, ["Go", "Find Anything…"])
      await expect(field).toBeFocused()
      await press(app, ["Go", "Find Anything…"])
      await expect(field).toHaveCount(0)

      const main = await tool(you, "reads", "workspace_opened", {})
      await press(app, ["Go", "Second"])
      await expect.poll(() => tool(you, "reads", "workspace_opened", {})).not.toBe(main)
      await press(app, ["File", "Open Workspace", "Main"])
      await expect.poll(() => tool(you, "reads", "workspace_opened", {})).toBe(main)
      await press(app, ["Go", "Second"])
      await expect.poll(() => tool(you, "reads", "workspace_opened", {})).not.toBe(main)

      await press(app, ["File", "Close Workspace"])
      await expect.poll(() => labelsIn(app, "Go")).not.toContain("Second")
      expect(await tool(you, "reads", "workspace_workspaces", {})).not.toMatch(/Second/)

      await press(app, ["Help", "Keyboard Shortcuts"])
      await expect(page.getByRole("dialog", { name: "Settings" })).toBeVisible()
      await expect(page.getByText("The menu bar's shortcuts.")).toBeVisible()
    })
  } finally {
    removed(you)
  }
})
