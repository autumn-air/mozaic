import { execFileSync } from "node:child_process"
import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"

const BUILT = path.resolve(import.meta.dirname, "../..", process.env.MOZAIC_BUILT ?? "target/e2e")

const git = (cwd: string, ...args: string[]) => {
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith("GIT_")))
  execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], { cwd, env, stdio: "ignore" })
}

const typeLine = async (page: Page, line: string) => {
  await page.getByRole("textbox", { name: "Terminal input" }).click()
  await page.keyboard.type(line)
  await page.keyboard.press("Enter")
}

export default async (page: Page, you: Profile, shots: string | undefined) => {
  if (shots) fs.mkdirSync(shots, { recursive: true })
  fs.cpSync(path.join(BUILT, "fixtures/extensions/included"), path.join(you.config, "extensions/included"), {
    recursive: true,
  })
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "mz-include-"))
  try {
    const repo = path.join(root, "lakes")
    fs.mkdirSync(repo)
    git(repo, "init", "-q", "-b", "main")
    git(repo, "commit", "-q", "--allow-empty", "-m", "first")
    await typeLine(page, `cd '${repo}'`)
    await page
      .getByRole("navigation", { name: "Left rail" })
      .getByRole("button", { name: "Included", exact: true })
      .click({ timeout: 60_000 })
    const left = page.getByRole("complementary", { name: "Left sidebar" })
    const branch = left.locator(".kit-include").getByText("main", { exact: true })
    await expect(branch).toBeVisible({ timeout: 60_000 })
    await expect(left.getByText("Branch", { exact: true })).toBeVisible()
    await expect(left.getByText("Can't show mozaic:nothing/there")).toBeVisible()
    if (shots) await page.screenshot({ path: path.join(shots, "include-loaded-and-failed.png"), scale: "css" })
    await typeLine(page, "git checkout -q -b feature")
    await expect(left.locator(".kit-include").getByText("feature", { exact: true })).toBeVisible({ timeout: 30_000 })
    await expect(branch).toHaveCount(0)
    if (shots) await page.screenshot({ path: path.join(shots, "include-followed.png"), scale: "css" })
  } finally {
    fs.rmSync(root, { recursive: true, force: true })
  }
}
