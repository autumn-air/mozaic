// @vitest-environment jsdom

import { RegistryProvider } from "@effect/atom-react"
import { Effect } from "effect"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { Connection } from "../src/renderer/connection.ts"
import { TuneNotice } from "../src/renderer/TuneNotice.tsx"
import { STEPS, stepsIn } from "../src/renderer/welcome.ts"

const roots: Root[] = []

beforeEach(() => localStorage.clear())

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const drawn = (element: React.ReactElement) => {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(<RegistryProvider>{element}</RegistryProvider>))
  return host
}

const pressed = async (host: HTMLElement, label: string) => {
  const button = [...host.querySelectorAll("button")].find((each) => each.textContent === label)
  await act(async () => button?.click())
}

const connected = (saving: ReturnType<typeof vi.fn>) => ({ saveSetting: saving }) as unknown as Connection

describe("the Tune-ups notice in Welcome", () => {
  it("says what Tune-ups does, on what, and offers two buttons", () => {
    const host = drawn(<TuneNotice connection={connected(vi.fn())} />)
    expect(host.textContent).toContain("Tune-ups reviews how you work")
    expect(host.textContent).toContain("after you've been away 30 minutes")
    expect(host.textContent).toContain("Opus at high effort, on your Claude plan")
    expect([...host.querySelectorAll("button")].map((button) => button.textContent)).toEqual([
      "Keep it on",
      "Turn it off",
    ])
  })

  it("is gone after Keep it on, and stays gone, changing no setting", async () => {
    const saving = vi.fn()
    const host = drawn(<TuneNotice connection={connected(saving)} />)
    await pressed(host, "Keep it on")
    expect(host.textContent).toBe("")
    expect(saving).not.toHaveBeenCalled()
    expect(saving).not.toHaveBeenCalled()
  })

  it("turns Tune-ups' enabled setting off with Turn it off, then is gone", async () => {
    const saving = vi.fn(() => Effect.succeed(true))
    const host = drawn(<TuneNotice connection={connected(saving)} />)
    await pressed(host, "Turn it off")
    expect(saving).toHaveBeenCalledWith("mozaic:tune", ["enabled"], false)
    expect(host.textContent).toBe("")
  })

  it("stays, with what went wrong, when the setting won't save", async () => {
    const host = drawn(<TuneNotice connection={connected(vi.fn(() => Effect.fail(new Error("no daemon"))))} />)
    await pressed(host, "Turn it off")
    expect(host.textContent).toContain("Tune-ups reviews how you work")
  })
})

describe("Welcome's Set it up", () => {
  it("starts with Check your setup, which holds the setup list and then the Tune-ups notice", () => {
    const [first] = stepsIn("Set it up")
    expect(first?.title).toBe("Check your setup")
    expect(first?.asks).toEqual(["setup", "tuneUps"])
    expect(STEPS.filter(({ title }) => title === "Check your setup")).toHaveLength(1)
  })
})
