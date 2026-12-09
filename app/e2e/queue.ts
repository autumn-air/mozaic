import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { eventRow, seedLog } from "./seed.ts"

const NOW = Date.now()
const MOZAIC = "/work/mozaic"
const JIS = "/work/JIS"
const QUEUE_VERSION = "0.2.0"
const FIRST_SUMMARY = "Builds the first thing on the list, so you can try it today."
const FIRST_NOTE = "Waits for D458 to merge."

type Seeded = {
  readonly id: string
  readonly stage: string
  readonly project?: string
  readonly extra?: object
}

const item = ({ id, stage, project = MOZAIC, extra = {} }: Seeded) => ({
  id,
  title: `Item ${id}`,
  summary: null,
  said: null,
  asked: "2026-12-09",
  project,
  stage,
  size: null,
  restarts: null,
  numbers: null,
  brief: null,
  sketch: null,
  origin: "asked",
  note: null,
  question: null,
  touches: [],
  ...extra,
})

const merged = Array.from({ length: 12 }, (_, at) => item({ id: `done-${at}`, stage: "merged" }))

const seeded = [
  item({
    id: "first",
    stage: "next",
    extra: { size: "m", numbers: "D900", summary: FIRST_SUMMARY, note: FIRST_NOTE, touches: ["queue", "app"] },
  }),
  item({ id: "second", stage: "next", extra: { restarts: "yes" } }),
  item({ id: "third", stage: "next", project: JIS }),
  item({
    id: "pick",
    stage: "waiting",
    extra: {
      said: "Please make it so",
      note: "The queue sketch: 7 choices",
      brief: "/tmp/brief.md",
      question: "Is this still wanted?",
    },
  }),
  item({ id: "later", stage: "idea", extra: { origin: "followUp" } }),
  item({ id: "busy", stage: "building", extra: { size: "l" } }),
  ...merged,
]

export const seededQueue = (you: Profile) =>
  seedLog(
    you,
    seeded.map((each, at) =>
      eventRow(
        String(at + 1).padStart(26, "0"),
        NOW - 60_000 + at,
        "mozaic:queue",
        "item-added",
        { item: each },
        QUEUE_VERSION,
      ),
    ),
  )

const column = (page: Page, name: string) => page.getByRole("region", { name, exact: true })

const titles = (page: Page, name: string) => column(page, name).locator(".board-card-title").allTextContents()

const dragTo = async (page: Page, card: Locator, target: Locator, at: "above" | "inside") => {
  const from = await card.boundingBox()
  const to = await target.boundingBox()
  if (!from || !to) throw new Error("nothing to drag between")
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2)
  await page.mouse.down()
  const y = at === "above" ? to.y + 2 : to.y + to.height / 2
  await page.mouse.move(to.x + to.width / 2, y, { steps: 10 })
  await page.mouse.up()
}

const shot = async (page: Page, shots: string | undefined, name: string) => {
  if (!shots) return
  fs.mkdirSync(shots, { recursive: true })
  await page.screenshot({ path: path.join(shots, `${name}.png`) })
}

const widened = async (page: Page) => {
  const edge = page.getByRole("separator", { name: "Resize the right sidebar" })
  await edge.focus()
  for (let step = 0; step < 30; step++) await page.keyboard.press("ArrowLeft")
}

const up = (page: Page, title: RegExp) => column(page, "Up next").getByRole("button", { name: title })

export const queueBoardTakesYourOrder = async (page: Page, shots?: string) => {
  await page
    .getByRole("button", { name: /^Queue/ })
    .first()
    .click()
  const board = page.getByRole("region", { name: "Build queue" })
  await expect(board).toBeVisible({ timeout: 60_000 })
  await expect(page.getByRole("button", { name: /^Queue/ }).first()).toContainText("1")
  expect(await titles(page, "Up next")).toEqual(["Item first", "Item second", "Item third"])
  expect(await titles(page, "Merged")).toHaveLength(10)
  await expect(column(page, "Merged")).toContainText("10 of 12")
  await shot(page, shots, "board-narrow")

  await column(page, "Waiting on you")
    .getByRole("button", { name: /Item pick/ })
    .click()
  const detail = page.getByRole("region", { name: "Where it stands" })
  await expect(detail).toContainText("Waiting on you")
  await expect(detail).toContainText("The queue sketch: 7 choices")
  await expect(page.getByText("Please make it so")).toBeVisible()
  await expect(page.getByText("Is this still wanted?")).toBeVisible()
  await expect(page.getByRole("button", { name: "Open the brief" })).toBeVisible()
  await shot(page, shots, "page-narrow")
  await expect(board).toBeHidden()
  await page.getByRole("button", { name: /Queue/ }).filter({ hasText: "‹" }).click()
  await expect(board).toBeVisible()

  await widened(page)
  await up(page, /Item third/).scrollIntoViewIfNeeded()
  await dragTo(page, up(page, /Item third/), up(page, /Item first/), "above")
  await expect.poll(() => titles(page, "Up next")).toEqual(["Item third", "Item first", "Item second"])

  await column(page, "Building").scrollIntoViewIfNeeded()
  await dragTo(page, up(page, /Item first/), column(page, "Building"), "inside")
  await expect(page.getByText(/Claude moves cards into Building/)).toBeVisible()
  expect(await titles(page, "Up next")).toEqual(["Item third", "Item first", "Item second"])
  expect(await titles(page, "Building")).toEqual(["Item busy"])

  await column(page, "Idea")
    .getByRole("button", { name: /Item later/ })
    .click({ button: "right" })
  await page.getByRole("menuitem", { name: "Move to top" }).click()
  await expect.poll(() => titles(page, "Up next")).toEqual(["Item later", "Item third", "Item first", "Item second"])

  await up(page, /Item second/).click({ button: "right" })
  await page.getByRole("menuitem", { name: "Move to top" }).click()
  await expect.poll(() => titles(page, "Up next")).toEqual(["Item second", "Item later", "Item third", "Item first"])

  await up(page, /Item first/).click({ button: "right" })
  await page.getByRole("menuitem", { name: "Drop" }).click()
  await expect.poll(() => titles(page, "Up next")).toEqual(["Item second", "Item later", "Item third"])

  await up(page, /Item third/).click()
  await expect(detail).toContainText("Up next")
  await shot(page, shots, "page-wide")
  await page.getByRole("button", { name: /Queue/ }).filter({ hasText: "‹" }).click()
  await expect(board).toBeVisible()
}

const widthOf = async (locator: Locator) => (await locator.boundingBox())?.width ?? 0

export const queueFillsAPanel = async (page: Page, shots?: string, wide = false) => {
  await page
    .getByRole("button", { name: /^Queue/ })
    .first()
    .click({ button: "right" })
  await page.getByRole("menuitem", { name: "Open as" }).click()
  await page.getByRole("menuitemradio", { name: "Panel" }).click()
  const board = page.getByRole("region", { name: "Build queue" })
  await expect(board).toBeVisible({ timeout: 60_000 })
  const panel = page.locator(".app-panel").filter({ has: page.locator(".kit-board") })
  await shot(page, shots, "panel-board")
  expect(await widthOf(board)).toBeGreaterThan((await widthOf(panel)) * 0.8)

  await column(page, "Waiting on you")
    .getByRole("button", { name: /Item pick/ })
    .click()
  const detail = page.getByRole("region", { name: "Where it stands" })
  await expect(detail).toBeVisible()
  await shot(page, shots, wide ? "panel-page-wide" : "panel-page")
  if (wide) {
    await expect(board).toBeVisible()
    expect(await widthOf(board)).toBeGreaterThan((await widthOf(panel)) * 0.4)
  } else await expect(board).toBeHidden()

  await page.getByRole("button", { name: /Queue/ }).filter({ hasText: "‹" }).click()
  await expect(detail).toBeHidden()
  await expect(board).toBeVisible()
  expect(await widthOf(board)).toBeGreaterThan((await widthOf(panel)) * 0.8)

  const first = up(page, /Item first/)
  await expect(first).toContainText(FIRST_SUMMARY)
  await first.click()
  const opened = panel.locator(".split-detail")
  await expect(opened.locator(".kit-header-description")).toHaveText(FIRST_SUMMARY)
  await expect(opened.getByRole("heading", { name: "Notes" })).toBeVisible()
  await expect(opened).toContainText(FIRST_NOTE)
  await expect(detail).toContainText("Changes")
  await expect(detail).toContainText("queue, app")
  await shot(page, shots, "panel-notes")
}
