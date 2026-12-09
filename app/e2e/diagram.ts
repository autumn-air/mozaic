import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { type Profile, settled } from "./mozaic.ts"
import { drawDiagram, readDiagram } from "./tools.ts"

const LABEL = "Where the nine codes come from"

const drawing = {
  diagram: "bond-codes-flow",
  label: LABEL,
  nodes: [
    { id: "lists", label: "CheckTypes lists", change: "added" },
    { id: "tables", label: "CheckType tables", shape: "cylinder", change: "added" },
    { id: "labels", label: "PaydownCodes.Labels", change: "changed" },
    { id: "page", label: "Bond Codes page", shape: "stadium" },
  ],
  edges: [
    { from: "lists", to: "tables", label: "HasData seed" },
    { from: "lists", to: "labels", label: "names" },
    { from: "tables", to: "page" },
  ],
}

type Read = { readonly nodes: readonly { readonly id: string; readonly at?: { x: number; y: number } | null }[] }

const placeOf = async (page: Page, you: Profile, node: string) => {
  const [read] = JSON.parse(await readDiagram(page, you, drawing.diagram)) as Read[]
  return read?.nodes.find((each) => each.id === node)?.at ?? null
}

const boxOf = async (over: Locator) => {
  const found = await over.boundingBox()
  if (!found) throw new Error("it isn't on screen")
  return found
}

const dragBy = async (page: Page, over: Locator, by: { x: number; y: number }) => {
  const from = await boxOf(over)
  const start = { x: from.x + from.width / 2, y: from.y + from.height / 2 }
  await page.mouse.move(start.x, start.y)
  await page.mouse.down()
  await page.mouse.move(start.x + by.x, start.y + by.y, { steps: 8 })
  await page.mouse.up()
}

const near = (found: number, wanted: number) => Math.abs(found - wanted) < 2

const shoot = async (page: Page, shots: string | undefined, name: string) => {
  if (!shots) return
  fs.mkdirSync(shots, { recursive: true })
  await page.screenshot({ path: path.join(shots, name) })
}

export const diagramOnCanvas = async (page: Page, you: Profile, shots?: string) => {
  await drawDiagram(page, you, drawing)
  const diagram = page.locator("section.diagram")
  const figure = diagram.getByRole("figure", { name: LABEL })
  await expect(figure).toBeVisible({ timeout: 30_000 })
  await expect(page.locator(".tp").filter({ has: figure })).toHaveCount(0)
  await expect(figure.locator(".graph-node")).toHaveCount(drawing.nodes.length)
  await expect(figure.locator(".graph-edge-label")).toHaveCount(2)
  await expect(diagram.locator(".diagram-name")).toHaveText(LABEL)
  const shadow = await figure
    .locator(".graph-shape")
    .first()
    .evaluate((shape) => getComputedStyle(shape).filter)
  expect(shadow).toContain("drop-shadow")
  await page.getByRole("button", { name: "Fit all panels" }).click()
  await settled(figure)
  await shoot(page, shots, "1-drawn.png")

  const labels = figure.locator('.graph-node[data-node="labels"]')
  const lists = figure.locator('.graph-node[data-node="lists"]')
  const arrow = figure.locator("path.graph-edge").nth(1)
  const [before, still, line] = [await boxOf(labels), await boxOf(lists), await arrow.getAttribute("d")]
  await dragBy(page, labels, { x: 160, y: 60 })
  await expect.poll(() => placeOf(page, you, "labels")).not.toBeNull()
  const after = await boxOf(labels)
  expect(near(after.x - before.x, 160)).toBe(true)
  expect(near(after.y - before.y, 60)).toBe(true)
  expect(await boxOf(lists)).toEqual(still)
  expect(await arrow.getAttribute("d")).not.toBe(line)
  expect(await placeOf(page, you, "lists")).toBeNull()
  await expect(labels).toHaveClass(/selected/)
  await shoot(page, shots, "2-shape-moved.png")

  const moved = await placeOf(page, you, "labels")
  const name = diagram.locator(".diagram-name")
  const [named, shape] = [await boxOf(name), await boxOf(labels)]
  await dragBy(page, name, { x: -120, y: 90 })
  await expect.poll(async () => near((await boxOf(name)).x - named.x, -120)).toBe(true)
  const [nameNow, shapeNow] = [await boxOf(name), await boxOf(labels)]
  expect(near(nameNow.y - named.y, 90)).toBe(true)
  expect(near(shapeNow.x - shape.x, -120)).toBe(true)
  expect(near(shapeNow.y - shape.y, 90)).toBe(true)
  expect(await placeOf(page, you, "labels")).toEqual(moved)
  await shoot(page, shots, "3-diagram-moved.png")

  await page.getByRole("button", { name: "New panel" }).click()
  const menu = page.getByRole("menu", { name: "New panel" })
  await expect(menu.getByRole("menuitem", { name: /^New terminal/ })).toBeVisible()
  await expect(menu.getByRole("menuitem", { name: /Diagram/ })).toHaveCount(0)
  await page.keyboard.press("Escape")
  await expect(menu).toHaveCount(0)

  await name.click({ button: "right" })
  await page.getByRole("menuitem", { name: "Rename…" }).click()
  await name.getByPlaceholder("Diagram name").fill("Bond codes")
  await page.keyboard.press("Enter")
  await expect(name).toHaveText("Bond codes")

  await name.click({ button: "right" })
  await page.getByRole("menuitem", { name: "Remove from the canvas" }).click()
  await expect(diagram).toHaveCount(0)
}
