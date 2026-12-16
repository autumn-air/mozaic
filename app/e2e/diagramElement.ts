import type { ElectronApplication } from "@playwright/test"
import { expect, type Locator, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { drawDiagram } from "./tools.ts"

const LABEL = "Request flow"

const drawing = {
  diagram: "request-flow",
  label: LABEL,
  nodes: [
    { id: "gateway", label: "Gateway" },
    { id: "auth", label: "Auth service" },
    { id: "db", label: "DB", shape: "cylinder" },
  ],
  edges: [
    { from: "gateway", to: "auth", label: "checks" },
    { from: "auth", to: "db" },
  ],
}

const copiedFrom = async (page: Page, app: ElectronApplication, over: Locator) => {
  await app.evaluate(({ clipboard }) => clipboard.writeText(""))
  await over.click({ button: "right" })
  await page.getByRole("menuitem", { name: "Agent" }).click()
  await page.getByRole("menuitem", { name: /Copy as context/ }).click()
  await expect.poll(() => app.evaluate(({ clipboard }) => clipboard.readText()), { timeout: 30_000 }).not.toBe("")
  return app.evaluate(({ clipboard }) => clipboard.readText())
}

const onTheLine = async (line: Locator) => {
  const at = await line.evaluate((path: SVGPathElement) => {
    const point = path.getPointAtLength(path.getTotalLength() / 2).matrixTransform(path.getScreenCTM() as DOMMatrix)
    return { x: point.x, y: point.y }
  })
  return at
}

export const diagramElementGoesToTheAgent = async (page: Page, app: ElectronApplication, you: Profile) => {
  await drawDiagram(page, you, drawing)
  const diagram = page.locator("section.diagram")
  const figure = diagram.getByRole("figure", { name: LABEL })
  await expect(figure).toBeVisible({ timeout: 30_000 })
  await page.getByRole("button", { name: "Fit all panels" }).click()

  const shape = figure.locator('.graph-node[data-node="auth"]')
  expect(await copiedFrom(page, app, shape)).toBe(
    `I'm looking at “the diagram "${LABEL}", the shape "Auth service" (id auth; connects to "Gateway", "DB")”.`,
  )

  const chip = figure.locator(".graph-edge-label", { hasText: "checks" })
  expect(await copiedFrom(page, app, chip)).toBe(
    `I'm looking at “the diagram "${LABEL}", the arrow "checks" from "Gateway" to "Auth service" (ids gateway → auth)”.`,
  )

  await app.evaluate(({ clipboard }) => clipboard.writeText(""))
  const at = await onTheLine(figure.locator('.graph-edge-hit[data-from="auth"]'))
  await page.mouse.click(at.x, at.y, { button: "right" })
  await page.getByRole("menuitem", { name: "Agent" }).click()
  await page.getByRole("menuitem", { name: /Copy as context/ }).click()
  await expect
    .poll(() => app.evaluate(({ clipboard }) => clipboard.readText()), { timeout: 30_000 })
    .toBe(`I'm looking at “the diagram "${LABEL}", the arrow from "Auth service" to "DB" (ids auth → db)”.`)

  expect(await copiedFrom(page, app, diagram.locator(".diagram-name"))).toBe(`I'm looking at “${LABEL}”.`)
}
