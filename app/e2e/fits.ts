import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const action = (label: string) => ({ label, request: "mozaic:sketch/noop", payload: {} })

const CODE = `if (this.runProtected.length) {
  this.openRunsRead = inject(CheckWritingRunProtectionService).usersOnRuns(this.tenantKey).subscribe((users) => this.usersOnRuns.set(users))
}`

const PATCH = [
  "@@ -1,3 +1,3 @@",
  " const settings = inject(SettingsSectionService)",
  "-const runs = inject(CheckWritingRunProtectionService).usersOnRuns(this.tenantKey)",
  "+const runs = inject(CheckWritingRunProtectionService).usersOnRuns(this.tenantKey, { protectedOnly: true })",
].join("\n")

export const fitBlocks = () => [
  {
    headline: {
      title: "Refuse saves to run-protected settings while a court's run is open",
      number: "#30740",
      crumb: "MiCourt.Finance.Ui",
      state: { text: "Active", tone: "ok" },
      byline: [{ person: "Rehab Jadallah" }, { text: "wants to merge" }, { code: "66174-run-protection" }],
      primary: action("Approve"),
      actions: [action("Ask about this…"), action("Open the diff"), action("Copy as context")],
    },
  },
  {
    facts: {
      title: "Size",
      facts: [
        { label: "Files", value: "15" },
        { label: "Lines", value: "+1,088 / −7" },
        { label: "Commits", value: "9" },
      ],
    },
  },
  {
    facts: {
      title: "Written at",
      facts: [
        { label: "Code", value: "Key logic" },
        { label: "Context", value: "One line" },
        { label: "Domain", value: "I know it" },
      ],
    },
  },
  {
    header: {
      title: "Check writing settings",
      subtitle: "settings-section-page.component.ts",
      glyph: "CW",
      badges: [{ text: "Changed", tone: "warn" }, { text: "Angular" }, { text: "3 files" }],
      primary: action("Open"),
      actions: [action("Ask about this…"), action("Copy path")],
    },
  },
  {
    section: {
      title: "1. Warn on the section page who is on a run",
      count: "17 blocks",
      actions: [action("Ask about chunk 1…"), action("Copy as context")],
    },
  },
  { text: "The page asks for open runs only when its section lists run-protected settings:" },
  { code: { text: CODE, language: "typescript" } },
  {
    table: {
      columns: ["File", "What changed"],
      rows: [
        ["settings-section.ts", "optional runProtected labels on a section"],
        ["settings-section-page.component.ts", "reads open runs on load when the section lists any"],
        ["check-writing-run-protection.service.ts", "wraps the generated open-runs read"],
      ],
    },
  },
  {
    table: {
      columns: ["Lines", "File", "Tests"],
      rows: [
        ["+412", "settings-section-page.component.ts", "4"],
        ["+88", "run-banner.component.ts", "2"],
      ],
    },
  },
  { diff: { path: "settings-section-page.component.ts", patch: PATCH, added: 1, removed: 1, exact: true } },
  {
    listing: {
      entries: [
        {
          row: { label: "settings-section-page.component.ts", detail: "reads open runs on load", tone: "ok" },
          badges: [{ text: "Changed", tone: "warn" }],
          actions: [action("Open"), action("Ask…")],
        },
        { row: { label: "run-banner.component.ts", detail: "the yellow banner" }, badges: [], actions: [] },
      ],
    },
  },
  {
    graph: {
      label: "How they fit together",
      nodes: [
        { id: "a", label: "devtools", detail: "0.5.0" },
        { id: "b", label: "ask-and-run", detail: "0.3.0" },
        { id: "c", label: "agent", detail: "1.2.0" },
        { id: "d", label: "terminal", detail: "0.9.0" },
      ],
      edges: [
        { from: "a", to: "b" },
        { from: "a", to: "c" },
        { from: "b", to: "d" },
        { from: "c", to: "d" },
      ],
    },
  },
  {
    board: {
      label: "Queue",
      columns: [
        {
          key: "idea",
          title: "Idea",
          cards: [
            { key: "x", title: "Panels that fit where they are", kind: "Feature", badges: [], links: [] },
            { key: "y", title: "One problem card", badges: [], links: [] },
          ],
        },
        {
          key: "next",
          title: "Up next",
          cards: [{ key: "z", title: "Skeleton rows", badges: [], links: [] }],
        },
        { key: "done", title: "Done", cards: [] },
      ],
    },
  },
  { section: { title: "Background", count: "1 note", folds: 1, actions: [], priority: "fold" } },
  { text: "Run protection came from the March audit." },
  { card: { holds: 1, title: "Aside", badges: [], actions: [], rail: false, priority: "drop" } },
  { text: "An aside a narrow panel leaves out." },
  { action: action("Ask about this…") },
  { action: action("Copy as context") },
  { action: action("Open the diff") },
]

const WIDTHS = [280, 480, 800] as const

export const fitSketch = () => {
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-fits-")))
  const file = path.join(folder, "fits.sketch.json")
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "Fits", blocks: fitBlocks() }, null, 2))
  return { folder, file }
}

export const sketchGone = ({ folder, file }: { folder: string; file: string }) => {
  fs.rmSync(file, { force: true })
  fs.rmdirSync(folder)
}

export const sketchPanel = (page: Page, title: string) =>
  page.locator("section[data-panel]").filter({ hasText: title }).first()

export const sizedTo = (panel: Locator, width: number, height = 1400) =>
  panel.evaluate(
    (el: HTMLElement, [w, h]) => {
      el.style.width = `${w}px`
      el.style.height = `${h}px`
    },
    [width, height] as const,
  )

const middle = async (over: Locator) => {
  const box = await over.boundingBox()
  if (!box) throw new Error("it isn't on screen")
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

export const dockedRight = async (page: Page, panel: Locator, width: number) => {
  const name = (await panel.getAttribute("aria-label")) ?? ""
  await panel.hover()
  await page.getByRole("button", { name: `Open ${name} as a tab` }).click({ force: true })
  const tab = page.getByRole("tablist", { name: "Workspace tabs" }).getByRole("tab", { name, exact: true })
  const from = await middle(tab)
  const to = await middle(page.locator('[data-zone="right"]').first())
  await page.mouse.move(from.x, from.y)
  await page.mouse.down()
  await page.mouse.move(to.x, to.y, { steps: 8 })
  await page.mouse.up()
  const sidebar = page.getByRole("complementary", { name: "Right sidebar" })
  await expect(sidebar).toBeVisible()
  await page.evaluate(
    (wide) => document.querySelector<HTMLElement>(".with-right")?.style.setProperty("--right", `${wide}px`),
    width,
  )
  return sidebar.locator(".docked-body")
}

const headline = (panel: Locator) => panel.locator(".kit-headline")

const shown = (buttons: Locator) =>
  buttons.evaluateAll((all) =>
    all.filter((each) => (each as HTMLElement).offsetParent !== null).map((each) => each.textContent),
  )

const statsRead = (panel: Locator, title: string) =>
  panel.locator(`.kit-facts[aria-label="${title}"]`).evaluate((facts) => {
    const pairs = [...facts.querySelectorAll("dl > div")].map((pair) => {
      const [label, value] = [pair.querySelector("dt"), pair.querySelector("dd")].map(
        (part) => part?.getBoundingClientRect() ?? new DOMRect(),
      ) as [DOMRect, DOMRect]
      return { line: Math.round(value.top), valueFirst: value.left < label.left }
    })
    return {
      lines: new Set(pairs.map(({ line }) => line)).size < pairs.length,
      valueFirst: pairs.every(({ valueFirst }) => valueFirst),
    }
  })

const cellDisplay = (panel: Locator, at: number) =>
  panel
    .locator(".kit-table")
    .nth(at)
    .locator("td")
    .first()
    .evaluate((cell) => getComputedStyle(cell).display)

const fadeAtEnd = (panel: Locator) =>
  panel
    .locator(".kit-code")
    .first()
    .evaluate((code) => getComputedStyle(code).getPropertyValue("--fade-end"))

const scrolledToEnd = (panel: Locator) =>
  panel
    .locator(".kit-code")
    .first()
    .evaluate((code) => {
      code.scrollLeft = code.scrollWidth
    })

export const narrowTables = async (panel: Locator) => {
  await expect.poll(() => cellDisplay(panel, 0)).toBe("block")
  await expect.poll(() => cellDisplay(panel, 1)).toBe("table-cell")
  await expect.poll(() => fadeAtEnd(panel)).not.toBe("0px")
  await scrolledToEnd(panel)
  await expect.poll(() => fadeAtEnd(panel)).toBe("0px")
}

const graphRows = (panel: Locator) =>
  panel
    .locator(".graph .graph-node")
    .evaluateAll((nodes) => new Set(nodes.map((node) => (node as HTMLElement).style.top)).size)

const boardColumnShare = (panel: Locator) =>
  panel.locator(".kit-board").evaluate((board) => {
    const column = board.querySelector(".board-column") as HTMLElement
    return Math.round((column.offsetWidth / board.clientWidth) * 100)
  })

export const narrowWraps = async (panel: Locator) => {
  await expect.poll(() => graphRows(panel)).toBe(4)
  await expect.poll(() => boardColumnShare(panel)).toBeGreaterThan(80)
}

export const wideKeepsRows = async (panel: Locator) => {
  await expect.poll(() => graphRows(panel)).toBe(3)
  await expect.poll(() => boardColumnShare(panel)).toBeLessThan(50)
}

const background = (panel: Locator) => panel.getByRole("button", { name: /^Background/ })

export const narrowLeavesOut = async (panel: Locator) => {
  await expect(background(panel)).toHaveAttribute("aria-expanded", "false")
  await expect(panel.getByText("Run protection came from the March audit.")).toHaveCount(0)
  await expect(panel.locator('section[aria-label="Aside"]')).toBeHidden()
  await expect(panel.getByText("An aside a narrow panel leaves out.")).toHaveCount(0)
  await background(panel).click()
  await expect(panel.getByText("Run protection came from the March audit.")).toBeVisible()
}

export const wideKeepsAll = async (panel: Locator) => {
  await expect(background(panel)).toHaveAttribute("aria-expanded", "true")
  await expect(panel.getByText("Run protection came from the March audit.")).toBeVisible()
  await expect(panel.getByText("An aside a narrow panel leaves out.")).toBeVisible()
}

export const wideTables = async (panel: Locator) => {
  await expect.poll(() => cellDisplay(panel, 0)).toBe("table-cell")
}

export const narrowFolds = async (page: Page, panel: Locator) => {
  await expect.poll(() => shown(headline(panel).locator(".kit-button"))).toEqual(["Approve"])
  await expect.poll(() => statsRead(panel, "Size")).toEqual({ lines: true, valueFirst: true })
  await headline(panel).getByRole("button", { name: "More actions" }).click()
  const menu = page.getByRole("menu")
  await expect(menu.getByRole("menuitem")).toHaveText(["Ask about this…", "Open the diff", "Copy as context"])
  await page.keyboard.press("Escape")
  await expect(menu).toHaveCount(0)
}

export const wideShowsAll = async (panel: Locator) => {
  await expect
    .poll(() => shown(headline(panel).locator(".kit-button")))
    .toEqual(["Approve", "Ask about this…", "Open the diff", "Copy as context"])
  await expect(headline(panel).getByRole("button", { name: "More actions" })).toHaveCount(0)
  await expect.poll(() => statsRead(panel, "Size")).toEqual({ lines: false, valueFirst: false })
}

const shotsOf = async (page: Page, panel: Locator, shots: string, name: string) => {
  const scroller = panel.locator(".app-panel").first()
  const height = await scroller.evaluate((el) => el.scrollHeight)
  const step = await scroller.evaluate((el) => el.clientHeight)
  for (let top = 0, at = 0; top < height; top += step, at++) {
    await scroller.evaluate((el, to) => {
      el.scrollTop = to
    }, top)
    await page.waitForTimeout(100)
    await panel.screenshot({ path: path.join(shots, `${name}-${at}.png`) })
  }
}

export default async (page: Page, you: Profile) => {
  const shots = "/tmp/mozaic-shots-ui-phase3"
  const name = process.env.FITS_SHOT ?? "now"
  fs.mkdirSync(shots, { recursive: true })
  const made = fitSketch()
  try {
    await showSketch(page, you, made.file)
    const sketch = sketchPanel(page, "Fits")
    await expect(sketch).toBeVisible()
    await page.getByRole("button", { name: "Fit all panels" }).click()
    for (const width of WIDTHS) {
      await sizedTo(sketch, width, 760)
      await page.waitForTimeout(300)
      await shotsOf(page, sketch, shots, `${name}-${width}`)
    }
    await sizedTo(sketch, 800)
    const docked = await dockedRight(page, sketch, 280)
    await expect(docked.locator(".kit-headline")).toBeVisible()
    await page.screenshot({ path: path.join(shots, `${name}-window.png`) })
    await shotsOf(page, docked, shots, `${name}-docked`)
  } finally {
    sketchGone(made)
  }
}
