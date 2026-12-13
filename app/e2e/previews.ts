import fs from "node:fs"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { BATCH_MS } from "../src/renderer/canvas.ts"
import { focusedPanel, type Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

const FILES = ["a.ts", "b.ts", "c.ts", "d.ts"]

const repoWith = (home: string) => {
  const repo = path.join(home, "web")
  fs.mkdirSync(repo, { recursive: true })
  for (const file of FILES) fs.writeFileSync(path.join(repo, file), `export const ${file[0]} = 1\n`)
  return repo
}

const workspaceOf = async (you: Profile) => {
  const listed = await tool(you, "reads", "workspace_workspaces", {})
  const workspace = /"workspace"\s*:\s*"([^"]+)"/.exec(listed)?.[1]
  if (!workspace) throw new Error(`no workspace in ${listed}`)
  return workspace
}

const panelOf = (page: Page, file: string) => page.locator(`section[data-panel][aria-label*="${file}"]`)

const previewing = (page: Page, file: string) => panelOf(page, file).locator(".preview-badge")

export const previews = async (page: Page, you: Profile, shots?: string) => {
  const repo = repoWith(path.join(you.root, "home"))
  await expect(page.locator(".canvas")).toBeVisible()
  await tool(you, "acts", "workspace_add_folder", { workspace: await workspaceOf(you), folder: repo })
  await page.getByRole("navigation", { name: "Left rail" }).getByRole("button", { name: "Files" }).click()
  const root = page.locator(`.explorer-root[data-tip="${repo}"]`)
  await expect(root).toBeVisible()
  if ((await root.getAttribute("aria-expanded")) !== "true") await root.click()
  const entry = (file: string) => page.locator(`.tree-entry[data-tip="${path.join(repo, file)}"]`)
  const terminal = await page.locator("section[data-panel]").first().getAttribute("data-panel")
  const claudeShows = (file: string) =>
    tool(you, "acts", "file_open_at", { path: path.join(repo, file), line: 1, terminal })

  await entry("a.ts").click()
  await expect(previewing(page, "a.ts")).toHaveText("Preview")
  await expect(panelOf(page, "a.ts").getByRole("button", { name: "Keep" })).toBeVisible()

  await claudeShows("c.ts")
  await expect(previewing(page, "c.ts")).toHaveCount(1)
  await expect(panelOf(page, "a.ts")).toHaveCount(1)

  await entry("b.ts").click()
  await expect(previewing(page, "b.ts")).toHaveCount(1)
  await expect(panelOf(page, "a.ts")).toHaveCount(0)
  await expect(panelOf(page, "c.ts")).toHaveCount(1)

  await page.waitForTimeout(BATCH_MS + 500)
  await claudeShows("d.ts")
  await expect(previewing(page, "d.ts")).toHaveCount(1)
  await expect(panelOf(page, "c.ts")).toHaveCount(0)
  await expect(panelOf(page, "b.ts")).toHaveCount(1)
  if (shots) {
    fs.mkdirSync(shots, { recursive: true })
    await panelOf(page, "b.ts")
      .locator("header")
      .screenshot({ path: path.join(shots, "preview-header.png") })
  }

  await panelOf(page, "b.ts").getByRole("button", { name: "Keep" }).click()
  await expect(previewing(page, "b.ts")).toHaveCount(0)
  await expect(panelOf(page, "b.ts").getByRole("button", { name: "Keep" })).toHaveCount(0)
  await entry("a.ts").click()
  await expect(previewing(page, "a.ts")).toHaveCount(1)
  await expect(panelOf(page, "b.ts")).toHaveCount(1)

  await page.getByRole("navigation", { name: "Left rail" }).getByRole("button", { name: "Files" }).click()
  await expect(root).toBeHidden()
  await page.getByRole("button", { name: "Fit all panels" }).click()
  const typing = await focusedPanel(page, panelOf(page, "d.ts"))
  await typing.locator(".cm-content").click()
  await page.keyboard.type("x")
  await expect(previewing(page, "d.ts")).toHaveCount(0)
  await expect(panelOf(page, "d.ts")).toHaveCount(1)
}

export default async (page: Page, you: Profile) => previews(page, you)
