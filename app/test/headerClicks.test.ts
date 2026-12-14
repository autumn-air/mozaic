import { existsSync, readdirSync } from "node:fs"
import { homedir } from "node:os"
import { join } from "node:path"
import { chromium } from "playwright"
import { afterAll, beforeAll, describe, expect, it } from "vitest"
import { stylesheet } from "../scripts/stylesheet.ts"

const styles = stylesheet()
const cache = join(homedir(), "Library", "Caches", "ms-playwright")

const found = () => {
  const shells = existsSync(cache)
    ? readdirSync(cache).filter((name) => name.startsWith("chromium_headless_shell"))
    : []
  return shells
    .map((name) => join(cache, name, "chrome-mac", "headless_shell"))
    .concat(chromium.executablePath())
    .find((path) => existsSync(path))
}

const executablePath = found()
const available = executablePath !== undefined

const header = (id: string, buttons: readonly string[], running: boolean) => `
  <article class="block" id="${id}">
    <div class="block-header">
      <span class="caret" aria-hidden="true"></span>
      <span class="heading">
        <span class="command-line">
          <button type="button" class="block-toggle" aria-expanded="true"><code class="command">cargo test</code></button>
          <button type="button" class="copy">copy</button>
        </span>
        <span class="meta">2s</span>
      </span>
      ${running ? '<span class="stop"><button type="button" class="kit-button secondary small">Stop</button></span>' : ""}
      ${buttons.map((label) => `<button type="button" class="kit-button secondary small">${label}</button>`).join("")}
      <button type="button" class="block-menu">menu</button>
      <span class="chip">ok</span>
    </div>
  </article>`

const page = `<style>${styles}</style><div class="blocks">
  ${header("running", [], true)}
  ${header("finished", ["Re-run", "Copy output"], false)}
</div>`

describe.skipIf(!available)("a command block's header takes mouse clicks", () => {
  let browser: Awaited<ReturnType<typeof chromium.launch>>
  let tab: Awaited<ReturnType<Awaited<ReturnType<typeof chromium.launch>>["newPage"]>>

  beforeAll(async () => {
    browser = await chromium.launch({ executablePath })
    tab = await browser.newPage({ viewport: { width: 900, height: 300 } })
    await tab.setContent(page)
  }, 60_000)

  afterAll(async () => {
    await browser.close()
  }, 60_000)

  const hits = (block: string) =>
    tab.evaluate((id) => {
      const header = document.querySelector(`#${id} .block-header`) as HTMLElement
      return [...header.querySelectorAll("button:not(.block-toggle):not(.copy):not(.block-menu)")].map((button) => {
        const box = button.getBoundingClientRect()
        const hit = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2)
        return { label: button.textContent, hit: hit === button || button.contains(hit) }
      })
    }, block)

  it("hits Stop on a running command at its own centre", async () => {
    expect(await hits("running")).toEqual([{ label: "Stop", hit: true }])
  })

  it("hits each button on a finished command at its own centre", async () => {
    expect(await hits("finished")).toEqual([
      { label: "Re-run", hit: true },
      { label: "Copy output", hit: true },
    ])
  })

  it("still hits the toggle on the header's empty space", async () => {
    const hit = await tab.evaluate(() => {
      const header = document.querySelector("#finished .block-header") as HTMLElement
      const box = header.getBoundingClientRect()
      return document.elementFromPoint(box.x + box.width / 2, box.y + 2)?.className
    })
    expect(hit).toBe("block-toggle")
  })
})
