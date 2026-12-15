// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { OPEN_IT, OpenIt } from "../src/renderer/OpenIt.tsx"

afterEach(() => {
  document.body.innerHTML = ""
})

const source = (file: string) => readFileSync(join(__dirname, "../src/renderer", file), "utf8")

describe("the button What's new and Welcome open an app with", () => {
  it("reads Open it, named for its feature, and opens it when pressed", () => {
    Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
    const host = document.createElement("div")
    document.body.append(host)
    const opened = vi.fn()
    act(() => createRoot(host).render(<OpenIt title="Extensions app" onClick={opened} />))
    const button = host.querySelector("button")
    expect(button?.textContent).toBe("Open it")
    expect(button?.getAttribute("aria-label")).toBe("Open it: Extensions app")
    act(() => button?.click())
    expect(opened).toHaveBeenCalledTimes(1)
    expect(OPEN_IT).toBe("Open it")
  })

  it("is the one both lists use, so neither says Show me, which is catalog's", () => {
    for (const file of ["WhatsNew.tsx", "Welcome.tsx"]) {
      const text = source(file)
      expect(text, file).toContain("<OpenIt")
      expect(text, file).not.toMatch(/>\s*Show me\s*</)
      expect(text, file).not.toContain("Show me:")
    }
  })
})
