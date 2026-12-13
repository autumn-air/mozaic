import { execFileSync } from "node:child_process"
import { expect, type Locator, type Page } from "@playwright/test"
import { focusedPanel } from "./mozaic.ts"

const PORTS = [48111, 48112, 48113] as const

const serve = async (page: Page, input: Locator, port: number) => {
  await input.click()
  await page.keyboard.type(`python3 -m http.server ${port} --bind 127.0.0.1 >/dev/null 2>&1 &`)
  await page.keyboard.press("Enter")
}

export const stopServers = () => {
  for (const port of PORTS) {
    try {
      execFileSync("pkill", ["-f", `http.server ${port} `])
    } catch {}
  }
}

export const serverChips = async (page: Page) => {
  const input = page.getByRole("textbox", { name: "Terminal input" })
  const terminal = page.locator("section[data-panel]").filter({ has: input })
  await expect(terminal).toBeVisible()
  await focusedPanel(page, terminal)
  const chip = (name: RegExp | string) => terminal.getByRole("button", { name })
  const grouped = (count: number | string) => chip("Servers").filter({ hasText: new RegExp(`^${count} servers`) })

  await serve(page, input, PORTS[0])
  await expect(chip(new RegExp(`python3?\\s*:${PORTS[0]}`, "i"))).toBeVisible({ timeout: 60_000 })
  await expect(terminal.getByText(`:${PORTS[0]}`)).toBeVisible()
  await expect(grouped("\\d")).toHaveCount(0)

  await serve(page, input, PORTS[1])
  await expect(grouped(2)).toBeVisible({ timeout: 60_000 })
  await expect(terminal.getByText(`:${PORTS[0]}`)).toHaveCount(0)

  await serve(page, input, PORTS[2])
  await expect(grouped(3)).toBeVisible({ timeout: 60_000 })

  await grouped(3).click()
  const list = page.getByRole("dialog", { name: /Servers/ })
  await expect(list).toBeVisible()
  await expect(list.getByRole("button", { name: "Stop" })).toHaveCount(3)
  await expect(list.getByRole("button", { name: "Open" })).toHaveCount(3)
  await list.getByRole("button", { name: "Stop" }).first().click()
  await expect(grouped(2)).toBeVisible({ timeout: 60_000 })
}
