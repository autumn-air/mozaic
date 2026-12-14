// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { describe, expect, it } from "vitest"
import { GroupHead, groupShows, useGroupFolds } from "../src/renderer/GroupHead.tsx"
import { type PanelMemory, panelMemory, remembered, type Storing } from "../src/renderer/panelMemory.ts"

const storage = (): Storing => {
  let held: string | null = null
  return {
    getItem: () => held,
    setItem: (_, value) => {
      held = value
    },
  }
}

type Groups = { memory: PanelMemory; app: string; names: readonly string[]; searching: boolean }

function Groups({ memory, app, names, searching }: Groups) {
  const folds = useGroupFolds(memory, app)
  return (
    <div>
      {names.map((name) => (
        <GroupHead
          key={name}
          group={name}
          count={3}
          closed={folds.closed(name)}
          searching={searching}
          onToggle={() => folds.toggle(name)}
        />
      ))}
    </div>
  )
}

const drawn = (memory: PanelMemory, names: readonly string[], searching = false, app = "mozaic:catalog") => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  act(() => root.render(<Groups memory={memory} app={app} names={names} searching={searching} />))
  return {
    host,
    root,
    again: (next: boolean) =>
      act(() => root.render(<Groups memory={memory} app={app} names={names} searching={next} />)),
  }
}

const head = (host: HTMLElement, group: string) =>
  [...host.querySelectorAll("button")].find((each) => each.textContent?.includes(group)) as HTMLButtonElement

describe("a group head that folds", () => {
  it("starts open, and a click folds it and a second opens it", () => {
    const { host } = drawn(panelMemory(storage()), ["Panels", "Rail apps"])
    expect(head(host, "Panels").getAttribute("aria-expanded")).toBe("true")
    act(() => head(host, "Panels").click())
    expect(head(host, "Panels").getAttribute("aria-expanded")).toBe("false")
    expect(head(host, "Panels").textContent).toContain("▸")
    expect(head(host, "Rail apps").getAttribute("aria-expanded")).toBe("true")
    act(() => head(host, "Panels").click())
    expect(head(host, "Panels").getAttribute("aria-expanded")).toBe("true")
  })

  it("keeps its count while folded", () => {
    const { host } = drawn(panelMemory(storage()), ["Panels"])
    act(() => head(host, "Panels").click())
    expect(head(host, "Panels").textContent).toContain("3")
  })

  it("is still folded when drawn again, and a new group starts open", () => {
    const memory = panelMemory(storage())
    const first = drawn(memory, ["Panels"])
    act(() => head(first.host, "Panels").click())
    act(() => first.root.unmount())
    const second = drawn(memory, ["Panels", "Fresh"])
    expect(head(second.host, "Panels").getAttribute("aria-expanded")).toBe("false")
    expect(head(second.host, "Fresh").getAttribute("aria-expanded")).toBe("true")
  })

  it("is still folded after the window restarts", () => {
    const held = storage()
    const memory = panelMemory(held, "folds")
    const first = drawn(memory, ["Panels"])
    act(() => head(first.host, "Panels").click())
    memory.flush()
    const second = drawn(panelMemory(held, "folds"), ["Panels"])
    expect(head(second.host, "Panels").getAttribute("aria-expanded")).toBe("false")
  })

  it("remembers each app's folds apart", () => {
    const memory = panelMemory(storage())
    const one = drawn(memory, ["Panels"], false, "mozaic:catalog")
    act(() => head(one.host, "Panels").click())
    const other = drawn(memory, ["Panels"], false, "mozaic:queue")
    expect(head(other.host, "Panels").getAttribute("aria-expanded")).toBe("true")
  })

  it("shows its matches while searching, and goes back to its fold when the search clears", () => {
    const memory = panelMemory(storage())
    const { host, again } = drawn(memory, ["Panels"])
    act(() => head(host, "Panels").click())
    again(true)
    expect(head(host, "Panels").getAttribute("aria-expanded")).toBe("true")
    again(false)
    expect(head(host, "Panels").getAttribute("aria-expanded")).toBe("false")
    expect(groupShows(true, true)).toBe(true)
    expect(groupShows(true, false)).toBe(false)
  })
})

describe("what folds a panel memory keeps", () => {
  it("keeps only the folded groups, and forgets a group once it opens", () => {
    const folded = remembered({}, "app", { folds: { Panels: true } })
    expect(folded).toEqual({ app: { folds: { Panels: true } } })
    expect(remembered(folded, "app", { folds: { Panels: false } })).toEqual({})
  })
})
