// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest"
import { anchorOf, cardAt, showCard } from "../src/renderer/waitingCard.ts"

const page = () => {
  document.body.innerHTML = `
    <form data-anchor="1-1-0" tabindex="-1"></form>
    <form data-anchor="1-1-1" tabindex="-1"></form>
    <form data-anchor="2-1-0" tabindex="-1"></form>`
  return document.body
}

describe("the pointer to a waiting question", () => {
  it("reads the anchor from its payload and nothing from a payload without one", () => {
    expect(anchorOf('{"anchor":"1-1-"}')).toBe("1-1-")
    expect(anchorOf("{}")).toBeNull()
    expect(anchorOf('{"anchor":""}')).toBeNull()
    expect(anchorOf("not json")).toBeNull()
  })

  it("finds the card whose name starts with the anchor, the first of a gathered card's pages", () => {
    const root = page()
    expect(cardAt(root, "1-1-")?.dataset.anchor).toBe("1-1-0")
    expect(cardAt(root, "2-1-")?.dataset.anchor).toBe("2-1-0")
    expect(cardAt(root, "3-1-")).toBeNull()
  })

  it("scrolls to the card and focuses it, and says when there is none", async () => {
    vi.stubGlobal("matchMedia", () => ({ matches: false }))
    const root = page()
    const card = cardAt(root, "2-1-")
    if (card === null) throw new Error("no card")
    card.scrollIntoView = vi.fn()
    expect(await showCard(root, "2-1-")).toBe(true)
    expect(card.scrollIntoView).toHaveBeenCalled()
    expect(document.activeElement).toBe(card)
    expect(await showCard(root, "9-9-")).toBe(false)
  })

  it("opens the folded turns, newest first, until the card shows, and closes the ones that held nothing", async () => {
    vi.stubGlobal("matchMedia", () => ({ matches: false }))
    document.body.innerHTML = ""
    const fold = (holds: boolean) => {
      const button = document.createElement("button")
      button.className = "chat-fold"
      button.setAttribute("aria-expanded", "false")
      button.onclick = () => {
        const open = button.getAttribute("aria-expanded") === "true"
        button.setAttribute("aria-expanded", String(!open))
        button.dataset.opened = String(!open)
        const form = button.parentElement?.querySelector("form")
        if (holds && !open && form === null) {
          const made = document.createElement("form")
          made.dataset.anchor = "3-1-0"
          made.tabIndex = -1
          made.scrollIntoView = vi.fn()
          button.parentElement?.append(made)
        }
      }
      const turn = document.createElement("article")
      turn.append(button)
      document.body.append(turn)
      return button
    }
    const oldest = fold(true)
    const newest = fold(false)
    expect(await showCard(document, "3-1-")).toBe(true)
    expect(newest.getAttribute("aria-expanded")).toBe("false")
    expect(oldest.getAttribute("aria-expanded")).toBe("true")
    expect(document.activeElement?.getAttribute("data-anchor")).toBe("3-1-0")
  })
})
