import http from "node:http"
import type { AddressInfo } from "node:net"
import { expect, type Locator, type Page } from "@playwright/test"
import { focusedPanel, settled } from "./mozaic.ts"

type Spot = { readonly x: number; readonly y: number }

export const served = async () => {
  const server = http.createServer((_, response) => {
    response.setHeader("content-type", "text/html")
    response.end("<title>Drags</title><h1>drags</h1>")
  })
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done))
  return { server, origin: `http://127.0.0.1:${(server.address() as AddressInfo).port}` }
}

export const openWebPanel = async (page: Page, origin: string) => {
  await page.getByRole("button", { name: "New panel" }).click()
  await page.getByRole("menuitem", { name: /Open a web page/ }).click()
  await page.getByPlaceholder(/A page to open/).fill(`${origin.replace("http://", "")}/one`)
  await page.keyboard.press("Enter")
  await expect(page.locator(".web-layer > .web-view")).toHaveCount(1)
  await page.getByRole("button", { name: "Fit all panels" }).click()
}

const middle = async (over: Locator): Promise<Spot> => {
  await settled(over)
  const box = await over.boundingBox()
  if (!box) throw new Error("there's nothing on screen to point at")
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

const letGoUnseen = async (page: Page, at: Spot) => {
  const cdp = await page.context().newCDPSession(page)
  await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", buttons: 0, ...at })
}

const freeSpace = async (page: Page, panels: Locator): Promise<Spot> => {
  const view = await page.locator(".canvas").boundingBox()
  if (!view) throw new Error("the canvas isn't on screen")
  const boxes = await panels.evaluateAll((all) =>
    all.map((panel) => {
      const { left, top, right, bottom } = panel.getBoundingClientRect()
      return { left, top, right, bottom }
    }),
  )
  for (let x = view.x + 20; x < view.x + view.width - 20; x += 20)
    for (let y = view.y + 80; y < view.y + view.height - 20; y += 20)
      if (!boxes.some((b) => x > b.left - 20 && x < b.right + 20 && y > b.top - 20 && y < b.bottom + 20))
        return { x, y }
  throw new Error("the canvas has no bare spot")
}

const positions = (panels: Locator) =>
  panels.evaluateAll((all) =>
    all.map((panel) => {
      const { left, top, width, height } = panel.getBoundingClientRect()
      return `${Math.round(left)},${Math.round(top)},${Math.round(width)},${Math.round(height)}`
    }),
  )

export const panningEndsWithoutARelease = async (page: Page, over: "panel" | "page") => {
  const panels = page.locator("section[data-panel]")
  const canvas = page.locator(".canvas")
  const start = await freeSpace(page, panels)
  const away =
    over === "page" ? await middle(page.locator(".web-layer > .web-view").first()) : await middle(panels.first())
  await page.mouse.move(start.x, start.y)
  await page.mouse.down()
  await page.mouse.move(start.x + 12, start.y + 6, { steps: 3 })
  await expect(canvas).toHaveClass(/panning/)
  await page.mouse.move(away.x, away.y, { steps: 3 })
  await letGoUnseen(page, away)
  await letGoUnseen(page, start)
  await expect(canvas).not.toHaveClass(/panning/)
  const before = await positions(panels)
  await page.mouse.move(start.x, start.y + 40, { steps: 4 })
  await page.mouse.move(start.x + 60, start.y + 80, { steps: 4 })
  expect(await positions(panels)).toEqual(before)
}

export const resizingEndsWithoutARelease = async (page: Page, over: "outside" | "page") => {
  const panels = page.locator("section[data-panel]")
  const panel = await focusedPanel(page, panels.first())
  await settled(panel)
  const edge = page.locator(".tp-edges").first().locator(".tp-edge.bottom")
  const at = await middle(edge)
  const away = over === "page" ? await middle(page.locator(".web-layer > .web-view").first()) : { x: at.x, y: 2 }
  await page.mouse.move(at.x, at.y)
  await page.mouse.down()
  await page.mouse.move(at.x, at.y - 30, { steps: 3 })
  await page.mouse.move(away.x, away.y, { steps: 3 })
  await letGoUnseen(page, away)
  await letGoUnseen(page, at)
  await settled(panel)
  const before = await positions(panels)
  await page.mouse.move(at.x, at.y + 60, { steps: 4 })
  await page.mouse.move(at.x + 80, at.y + 120, { steps: 4 })
  await settled(panel)
  expect(await positions(panels)).toEqual(before)
}
