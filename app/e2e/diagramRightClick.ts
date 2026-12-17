import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { type Profile, settled } from "./mozaic.ts"
import { drawDiagram, readDiagram } from "./tools.ts"

const LABEL = "Right-click flow"

const drawing = {
  diagram: "right-click-flow",
  label: LABEL,
  nodes: [
    { id: "gateway", label: "Gateway" },
    { id: "db", label: "DB", shape: "cylinder" },
  ],
  edges: [{ from: "gateway", to: "db" }],
}

type Read = {
  readonly nodes: readonly {
    readonly id: string
    readonly label: string
    readonly at?: { x: number; y: number } | null
  }[]
  readonly edges: readonly { readonly from: string; readonly to: string }[]
}

const read = async (page: Page, you: Profile, diagram: string) =>
  (JSON.parse(await readDiagram(page, you, diagram)) as Read[])[0] as Read

const emptySpot = async (page: Page) => {
  const found = await page.evaluate(() => {
    const canvas = document.querySelector(".canvas")?.getBoundingClientRect()
    if (!canvas) return null
    for (let y = canvas.top + canvas.height - 30; y > canvas.top + 40; y -= 24)
      for (let x = canvas.left + 30; x < canvas.right - 30; x += 24) {
        const hit = document.elementFromPoint(x, y)
        if (hit?.classList.contains("canvas") || hit?.classList.contains("world")) return { x, y }
      }
    return null
  })
  if (!found) throw new Error("no empty canvas to right-click")
  return found
}

const crop = async (page: Page, shots: string | undefined, name: string, over: Locator, pad = 0) => {
  if (!shots) return
  fs.mkdirSync(shots, { recursive: true })
  const box = await over.boundingBox()
  if (!box) return
  await page.screenshot({
    path: path.join(shots, name),
    clip: {
      x: Math.max(0, box.x - pad),
      y: Math.max(0, box.y - pad),
      width: box.width + 2 * pad,
      height: box.height + 2 * pad,
    },
  })
}

const typeName = async (page: Page, figure: Locator, name: string) => {
  const field = figure.getByRole("textbox", { name: "Shape label" })
  await expect(field).toBeVisible({ timeout: 15_000 })
  await expect(field).toHaveValue("New shape")
  await field.fill(name)
  await page.keyboard.press("Enter")
  await expect(figure.locator(".graph-node", { hasText: name })).toBeVisible({ timeout: 15_000 })
}

export const rightClickANewShape = async (page: Page, you: Profile, shots?: string) => {
  await drawDiagram(page, you, drawing)
  const diagram = page.locator("section.diagram")
  const figure = diagram.getByRole("figure", { name: LABEL })
  await expect(figure).toBeVisible({ timeout: 30_000 })
  await page.getByRole("button", { name: "Fit all panels" }).click()
  await settled(figure)

  const spot = await emptySpot(page)
  await page.mouse.click(spot.x, spot.y, { button: "right" })
  const canvasMenu = page.getByRole("menu", { name: "Canvas" })
  await expect(canvasMenu.getByRole("menuitem").first()).toHaveText("New shape")
  await expect(canvasMenu.getByRole("menuitem", { name: /New panel/ })).toBeVisible()
  await crop(page, shots, "built-1-canvas-menu.png", canvasMenu)
  await canvasMenu.getByRole("menuitem", { name: "New shape" }).click()
  await typeName(page, figure, "Cache")
  let now = await read(page, you, drawing.diagram)
  const cache = now.nodes.find((each) => each.label === "Cache")
  expect(cache).toBeDefined()
  expect(cache?.at).toBeTruthy()
  expect(now.edges).toHaveLength(1)

  await page.getByRole("button", { name: "Fit all panels" }).click()
  await settled(figure)
  await figure.locator('.graph-node[data-node="gateway"]').click({ button: "right" })
  const shapeMenu = page.getByRole("menu", { name: "Panel actions" })
  await expect(shapeMenu.getByRole("menuitem").first()).toHaveText("New shape")
  await crop(page, shots, "built-2-shape-menu.png", shapeMenu)
  await shapeMenu.getByRole("menuitem", { name: "New shape" }).click()
  await typeName(page, figure, "Queue")
  now = await read(page, you, drawing.diagram)
  const queue = now.nodes.find((each) => each.label === "Queue")
  expect(now.edges).toContainEqual(expect.objectContaining({ from: "gateway", to: queue?.id }))
  const gateway = now.nodes.find((each) => each.id === "gateway")
  const below = (queue?.at?.y ?? 0) > (gateway?.at?.y ?? 0)
  const unmoved = gateway?.at === null || gateway?.at === undefined
  expect(below || unmoved).toBe(true)
  const [top, under] = [
    await figure.locator('.graph-node[data-node="gateway"]').boundingBox(),
    await figure.locator(".graph-node", { hasText: "Queue" }).boundingBox(),
  ]
  expect((under?.y ?? 0) > (top?.y ?? 0) + (top?.height ?? 0)).toBe(true)
  await crop(page, shots, "built-3-shape-below.png", figure, 40)

  await diagram.locator(".diagram-name").click({ button: "right" })
  await expect(page.getByRole("menu", { name: "Panel actions" }).getByRole("menuitem").first()).toHaveText("New shape")
  await page.getByRole("menuitem", { name: "Remove from the canvas" }).click()
  await expect(diagram).toHaveCount(0)

  const empty = await emptySpot(page)
  await page.mouse.click(empty.x, empty.y, { button: "right" })
  await page.getByRole("menu", { name: "Canvas" }).getByRole("menuitem", { name: "New shape" }).click()
  const made = page.locator("section.diagram")
  await expect(made.locator(".diagram-name")).toHaveText("Diagram", { timeout: 15_000 })
  await typeName(page, made.getByRole("figure"), "First")
  now = await read(page, you, "Diagram")
  expect(now.nodes.map((each) => each.label)).toEqual(["First"])
  await crop(page, shots, "built-4-new-diagram.png", made.getByRole("figure"), 40)
}
