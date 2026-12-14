// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { AgentDown, agentDownDetail } from "../src/renderer/AgentDown.tsx"
import { agentDownReason } from "../src/renderer/problems.ts"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
  vi.unstubAllGlobals()
})

describe("when your agent can't start", () => {
  it("takes the reason from what the agent said, and nothing from other problems", () => {
    expect(agentDownReason("Your agent can't start yet: claude isn't on your login shell's PATH")).toBe(
      "claude isn't on your login shell's PATH",
    )
    expect(agentDownReason("Your agent can't start yet")).toBe("")
    expect(agentDownReason("Drop a PNG, JPEG, or GIF picture")).toBeNull()
    expect(agentDownReason(undefined)).toBeNull()
  })

  it("says what to do next", () => {
    expect(agentDownDetail("claude isn't on your login shell's PATH")).toBe(
      "claude isn't on your login shell's PATH. Fix it below, then try again.",
    )
  })

  it("draws the banner and the setup list in place of the field", async () => {
    const setupCheck = vi.fn(() =>
      Promise.resolve({
        checks: [
          {
            name: "Claude Code",
            problem: "isn't installed",
            fix: { run: "curl -fsSL https://claude.ai/install.sh | bash" },
            optional: false,
          },
          { name: "node v22.1.0", problem: null, fix: null, optional: false },
        ],
      }),
    )
    vi.stubGlobal("mozaic", { setupCheck })
    Object.assign(window, { mozaic: { setupCheck } })
    const host = document.createElement("div")
    document.body.append(host)
    const root = createRoot(host)
    roots.push(root)
    await act(async () =>
      root.render(<AgentDown reason="claude isn't on your login shell's PATH" onTryAgain={() => {}} />),
    )
    expect(host.querySelector(".kit-banner b")?.textContent).toBe("Your agent can't start yet")
    expect(host.textContent).toContain("Fix it below, then try again.")
    expect(host.textContent).toContain("Claude Code isn't installed")
    expect([...host.querySelectorAll("button")].map((each) => each.textContent)).toContain("Install…")
    expect(host.querySelector("textarea")).toBeNull()
    expect([...host.querySelectorAll("button")].map((each) => each.textContent)).toContain("Try again")
  })
})
