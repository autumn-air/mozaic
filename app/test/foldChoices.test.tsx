// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { describe, expect, it } from "vitest"
import { useFoldChoices } from "../src/renderer/foldChoices.ts"
import { type PanelMemory, panelMemory, type Storing } from "../src/renderer/panelMemory.ts"

const storage = (): Storing => {
  let held: string | null = null
  return {
    getItem: () => held,
    setItem: (_, value) => {
      held = value
    },
  }
}

type Props = { memory: PanelMemory; panel: string; keys: readonly string[] }

function Blocks({ memory, panel, keys }: Props) {
  const folds = useFoldChoices(memory, panel)
  return (
    <div>
      {keys.map((key, at) => {
        const open = folds.chosen(key) ?? at === 0
        return (
          <button key={key} type="button" aria-expanded={open} onClick={() => folds.choose(key, !open)}>
            {key}
          </button>
        )
      })}
    </div>
  )
}

const drawn = (props: Props) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  act(() => root.render(<Blocks {...props} />))
  return { host, root }
}

const toggle = (host: HTMLElement, key: string) =>
  [...host.querySelectorAll("button")].find((each) => each.textContent === key) as HTMLButtonElement

describe("the folds a panel keeps", () => {
  it("starts where the block says, and a click is remembered by the block's key", () => {
    const { host } = drawn({ memory: panelMemory(storage()), panel: "term", keys: ["a", "b"] })
    expect(toggle(host, "a").getAttribute("aria-expanded")).toBe("true")
    expect(toggle(host, "b").getAttribute("aria-expanded")).toBe("false")
    act(() => toggle(host, "a").click())
    act(() => toggle(host, "b").click())
    expect(toggle(host, "a").getAttribute("aria-expanded")).toBe("false")
    expect(toggle(host, "b").getAttribute("aria-expanded")).toBe("true")
  })

  it("is still there when the panel is drawn again, and new blocks before it change nothing", () => {
    const memory = panelMemory(storage())
    const first = drawn({ memory, panel: "term", keys: ["a", "b"] })
    act(() => toggle(first.host, "b").click())
    act(() => first.root.unmount())
    const again = drawn({ memory, panel: "term", keys: ["new", "a", "b"] })
    expect(toggle(again.host, "b").getAttribute("aria-expanded")).toBe("true")
    expect(toggle(again.host, "a").getAttribute("aria-expanded")).toBe("false")
  })

  it("comes back from what was saved, and belongs to its own panel", () => {
    const store = storage()
    const memory = panelMemory(store)
    const first = drawn({ memory, panel: "term", keys: ["a", "b"] })
    act(() => toggle(first.host, "b").click())
    memory.flush()
    const later = drawn({ memory: panelMemory(store), panel: "term", keys: ["a", "b"] })
    expect(toggle(later.host, "b").getAttribute("aria-expanded")).toBe("true")
    const other = drawn({ memory: panelMemory(store), panel: "other", keys: ["a", "b"] })
    expect(toggle(other.host, "b").getAttribute("aria-expanded")).toBe("false")
  })
})
