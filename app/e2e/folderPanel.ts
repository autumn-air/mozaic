import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

export const folderWith = (home: string) => {
  const repo = path.join(home, "web")
  fs.mkdirSync(path.join(repo, "src", "deep"), { recursive: true })
  fs.writeFileSync(path.join(repo, "src", "main.ts"), "export const main = 1\n")
  fs.writeFileSync(path.join(repo, "src", "deep", "inner.ts"), "export const inner = 2\n")
  fs.writeFileSync(path.join(repo, "notes.md"), "# Notes\n")
  return repo
}

const workspaceOf = async (you: Profile) => {
  const listed = await tool(you, "reads", "workspace_workspaces", {})
  const workspace = /"workspace"\s*:\s*"([^"]+)"/.exec(listed)?.[1]
  if (!workspace) throw new Error(`no workspace in ${listed}`)
  return workspace
}

const panelsOf = (page: Page) => page.locator("section[data-panel]")

const folderPanel = (page: Page, name: string) => panelsOf(page).filter({ has: page.getByRole("tree", { name }) })

const droppedAt = async (page: Page, row: Locator, where: { x: number; y: number }) => {
  await row.dragTo(page.locator(".canvas"), { targetPosition: where })
}

export const dragFolders = async (page: Page, you: Profile, repo: string, shots?: string) => {
  await expect(page.locator(".canvas")).toBeVisible()
  const workspace = await workspaceOf(you)
  await tool(you, "acts", "workspace_add_folder", { workspace, folder: repo })
  await page.getByRole("navigation", { name: "Left rail" }).getByRole("button", { name: "Files" }).click()
  await expect(page.locator(`.explorer-root[data-tip="${repo}"]`)).toBeVisible()
  const root = page.locator(`.explorer-root[data-tip="${repo}"]`)
  if ((await root.getAttribute("aria-expanded")) !== "true") await root.click()
  const src = page.locator(`.tree-entry[data-tip="${path.join(repo, "src")}"]`)
  await expect(src).toBeVisible()

  await droppedAt(page, src, { x: 500, y: 300 })
  const folder = folderPanel(page, "src")
  await expect(folder).toBeVisible()
  await expect(folder.locator(".explorer-root")).toHaveCount(1)
  await expect(folder.locator(".tree-entry", { hasText: "main.ts" })).toBeVisible()
  await expect(folder.locator(".tree-entry", { hasText: "notes.md" })).toHaveCount(0)
  await expect(folder.locator(".explorer-add")).toHaveCount(0)
  if (shots) {
    fs.mkdirSync(shots, { recursive: true })
    await page.screenshot({ path: path.join(shots, "folder-panel.png") })
  }

  await droppedAt(page, src, { x: 500, y: 300 })
  await expect(folderPanel(page, "src")).toHaveCount(1)

  await folder.locator(".tree-entry", { hasText: "deep" }).click()
  await expect(folder.locator(".tree-entry", { hasText: "inner.ts" })).toBeVisible()

  const notes = page.locator(`.explorer-root[data-tip="${repo}"] ~ .tree-entry`, { hasText: "notes.md" })
  await expect(notes).toBeVisible()
  await droppedAt(page, notes, { x: 600, y: 120 })
  await expect(panelsOf(page).filter({ has: page.getByRole("heading", { name: "Notes" }) })).toBeVisible()
  if (shots) await page.screenshot({ path: path.join(shots, "folder-panel-and-file.png") })
  await expect(page.locator(".drop-hint")).toHaveCount(0)
}

export default async (page: Page, you: Profile) => dragFolders(page, you, folderWith(path.join(you.root, "home")))
