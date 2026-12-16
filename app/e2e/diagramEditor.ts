import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { drawDiagram, readDiagram } from "./tools.ts"

const LABEL = "Editable flow"

const drawing = {
  diagram: "editable-flow",
  label: LABEL,
  nodes: [
    { id: "gateway", label: "Gateway" },
    { id: "db", label: "DB", shape: "cylinder" },
  ],
  edges: [{ from: "gateway", to: "db" }],
}

type Read = {
  readonly nodes: readonly { readonly id: string; readonly label: string; readonly shape?: string | null }[]
  readonly edges: readonly { readonly from: string; readonly to: string; readonly label?: string | null }[]
}

const read = async (page: Page, you: Profile) =>
  (JSON.parse(await readDiagram(page, you, drawing.diagram)) as Read[])[0] as Read

const centre = async (over: Locator) => {
  const found = await over.boundingBox()
  if (!found) throw new Error("it isn't on screen")
  return { x: found.x + found.width / 2, y: found.y + found.height / 2 }
}

const dragFrom = async (page: Page, over: Locator, to: { x: number; y: number }) => {
  const from = await centre(over)
  await page.mouse.move(from.x, from.y)
  await page.mouse.down()
  await page.mouse.move(to.x, to.y, { steps: 10 })
  await page.mouse.up()
}

const shoot = async (page: Page, shots: string | undefined, name: string) => {
  if (!shots) return
  fs.mkdirSync(shots, { recursive: true })
  await page.screenshot({ path: path.join(shots, name) })
}

export const editADiagram = async (page: Page, you: Profile, shots?: string) => {
  await drawDiagram(page, you, drawing)
  const diagram = page.locator("section.diagram")
  const figure = diagram.getByRole("figure", { name: LABEL })
  await expect(figure).toBeVisible({ timeout: 30_000 })
  await page.getByRole("button", { name: "Fit all panels" }).click()
  const node = (id: string) => figure.locator(`.graph-node[data-node="${id}"]`)

  await expect(figure.locator(".diagram-dot")).toHaveCount(0)
  await node("gateway").click()
  await expect(figure.locator(".diagram-dot")).toHaveCount(4)
  const bar = figure.getByRole("toolbar", { name: "Edit Gateway" })
  await expect(bar.getByRole("button")).toHaveText(["Outline", "Label", "Delete"])
  await shoot(page, shots, "editor-bar-and-dots.png")

  const room = await centre(node("gateway"))
  await dragFrom(page, figure.locator('.diagram-dot[data-dot="right"]'), { x: room.x - 150, y: room.y + 60 })
  const field = figure.getByRole("textbox", { name: "Shape label" })
  await expect(field).toBeVisible({ timeout: 15_000 })
  await expect(field).toHaveValue("New shape")
  await shoot(page, shots, "editor-relabel-box.png")
  await field.fill("Cache")
  await page.keyboard.press("Enter")
  await expect(figure.locator(".graph-node", { hasText: "Cache" })).toBeVisible()
  let now = await read(page, you)
  const added = now.nodes.find((each) => each.label === "Cache")
  expect(added).toBeDefined()
  expect(now.edges).toContainEqual(expect.objectContaining({ from: "gateway", to: added?.id }))

  await page.getByRole("button", { name: "Fit all panels" }).click()
  const cache = node(added?.id ?? "")
  await cache.click()
  await dragFrom(page, figure.locator('.diagram-dot[data-dot="bottom"]'), await centre(node("db")))
  await expect.poll(async () => (await read(page, you)).edges.length).toBe(3)
  now = await read(page, you)
  expect(now.edges).toContainEqual(expect.objectContaining({ from: added?.id, to: "db" }))

  await node("gateway").dblclick()
  const relabel = figure.getByRole("textbox", { name: "Shape label" })
  await relabel.fill("Edge gateway")
  await page.keyboard.press("Enter")
  await expect
    .poll(async () => (await read(page, you)).nodes.find((each) => each.id === "gateway")?.label)
    .toBe("Edge gateway")

  await figure.locator('.graph-edge-hit[data-from="gateway"][data-to="db"]').dispatchEvent("dblclick")
  const words = figure.getByRole("textbox", { name: "Arrow words" })
  await expect(words).toBeVisible()
  await words.fill("queries")
  await page.keyboard.press("Enter")
  await expect
    .poll(async () => (await read(page, you)).edges.find((each) => each.from === "gateway" && each.to === "db")?.label)
    .toBe("queries")

  await figure.locator(".graph-edge-label", { hasText: "queries" }).click()
  const arrowBar = figure.getByRole("toolbar", { name: /Edit the arrow from gateway to db/ })
  await expect(arrowBar.getByRole("button")).toHaveText(["Label", "Delete"])
  const [chip, beside] = [
    await figure.locator(".graph-edge-label", { hasText: "queries" }).boundingBox(),
    await arrowBar.boundingBox(),
  ]
  expect(beside && chip && beside.x >= chip.x + chip.width).toBe(true)
  await shoot(page, shots, "editor-arrow-bar.png")

  await node("db").click()
  await figure.getByRole("toolbar", { name: "Edit DB" }).getByRole("button", { name: "Outline" }).click()
  await figure.getByRole("button", { name: "hexagon" }).click()
  await expect.poll(async () => (await read(page, you)).nodes.find((each) => each.id === "db")?.shape).toBe("hexagon")

  await cache.click()
  await page.keyboard.press("Delete")
  await expect.poll(async () => (await read(page, you)).nodes.some((each) => each.label === "Cache")).toBe(false)
  now = await read(page, you)
  expect(now.edges.every((each) => each.from !== added?.id && each.to !== added?.id)).toBe(true)

  await node("db").click()
  await figure.getByRole("toolbar", { name: "Edit DB" }).getByRole("button", { name: "Delete" }).click()
  await expect.poll(async () => (await read(page, you)).nodes.map((each) => each.id)).toEqual(["gateway"])
  await shoot(page, shots, "editor-after-deletes.png")
}
