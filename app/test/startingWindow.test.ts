import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"

const opened = vi.hoisted(() => [] as FakeBrowserWindow[])

class FakeBrowserWindow {
  readonly options: Record<string, unknown>
  readonly heard = new Map<string, (...args: unknown[]) => void>()
  readonly shown = vi.fn()
  page: unknown[] = []

  constructor(options: Record<string, unknown>) {
    this.options = options
    opened.push(this)
  }

  on(event: string, listener: (...args: unknown[]) => void) {
    this.heard.set(event, listener)
  }

  once(event: string, listener: (...args: unknown[]) => void) {
    this.heard.set(event, listener)
  }

  show() {
    this.shown()
  }

  loadFile(...page: unknown[]) {
    this.page = page
    return Promise.resolve()
  }
}

vi.mock("electron", () => ({ BrowserWindow: FakeBrowserWindow }))

const { GETTING_READY, openStartingWindow, startingWindow } = await import("../src/main/startingWindow.ts")

const fake = (setting: { readonly test?: boolean } = {}) => {
  const happened: string[] = []
  const windows = { open: 0 }
  let closed = () => {}
  const starting = startingWindow({
    open: () => {
      happened.push("small window opened")
      windows.open += 1
      return {
        once: (_, listener) => {
          closed = listener
        },
        hide: () => happened.push("small window hidden"),
        destroy: () => {
          happened.push("small window gone")
          windows.open -= 1
          closed()
        },
      }
    },
    anyOpen: () => windows.open > 0,
    test: setting.test ?? false,
  })
  const closeIt = () => {
    windows.open -= 1
    closed()
  }
  const openReal = () => {
    happened.push("real window opened")
    windows.open += 1
  }
  const showError = () => happened.push("error shown")
  return { happened, windows, starting, closeIt, openReal, showError }
}

describe("the small window while Mozaic's daemon starts", () => {
  beforeEach(() => vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] }))
  afterEach(() => vi.useRealTimers())

  it("opens ten seconds after a daemon was started, and not before", () => {
    const { happened, starting } = fake()
    vi.advanceTimersByTime(60_000)
    expect(happened).toEqual([])
    starting.begun()
    vi.advanceTimersByTime(9_999)
    expect(happened).toEqual([])
    vi.advanceTimersByTime(1)
    expect(happened).toEqual(["small window opened"])
  })

  it("never opens when the daemon answers first", () => {
    const { happened, starting, openReal } = fake()
    starting.begun()
    vi.advanceTimersByTime(9_000)
    starting.answered()
    vi.advanceTimersByTime(60_000)
    starting.ready(openReal)
    vi.advanceTimersByTime(60_000)
    expect(happened).toEqual(["real window opened"])
  })

  it("counts again from a daemon started in place of the one that answered", () => {
    const { happened, starting } = fake()
    starting.begun()
    vi.advanceTimersByTime(9_000)
    starting.answered()
    starting.begun()
    vi.advanceTimersByTime(9_999)
    expect(happened).toEqual([])
    vi.advanceTimersByTime(1)
    expect(happened).toEqual(["small window opened"])
  })

  it("opens once, however many daemons are started", () => {
    const { happened, starting } = fake()
    starting.begun()
    vi.advanceTimersByTime(10_000)
    starting.answered()
    starting.begun()
    vi.advanceTimersByTime(60_000)
    expect(happened).toEqual(["small window opened"])
  })

  it("never opens for a test window", () => {
    const { happened, starting } = fake({ test: true })
    starting.begun()
    vi.advanceTimersByTime(180_000)
    expect(happened).toEqual([])
  })

  it("never opens when a window is already open", () => {
    const { happened, windows, starting } = fake()
    starting.begun()
    windows.open = 1
    vi.advanceTimersByTime(180_000)
    expect(happened).toEqual([])
  })

  it("goes once the real window has opened, so a window is always open", () => {
    const { happened, windows, starting, openReal } = fake()
    starting.begun()
    vi.advanceTimersByTime(10_000)
    starting.answered()
    starting.ready(openReal)
    expect(happened).toEqual(["small window opened", "real window opened", "small window gone"])
    expect(windows.open).toBe(1)
  })

  it("is hidden before an error shows, and goes after it", () => {
    const { happened, starting, showError } = fake()
    starting.begun()
    vi.advanceTimersByTime(10_000)
    starting.failed(showError)
    expect(happened).toEqual(["small window opened", "small window hidden", "error shown", "small window gone"])
  })

  it("doesn't open behind an error", () => {
    const { happened, starting, showError } = fake()
    starting.begun()
    vi.advanceTimersByTime(9_000)
    starting.failed(showError)
    vi.advanceTimersByTime(60_000)
    expect(happened).toEqual(["error shown"])
  })

  it("leaves nothing to open or say once you close it, since closing it quits", () => {
    const { happened, windows, starting, closeIt, openReal, showError } = fake()
    starting.begun()
    vi.advanceTimersByTime(10_000)
    closeIt()
    starting.answered()
    starting.begun()
    vi.advanceTimersByTime(60_000)
    starting.ready(openReal)
    starting.failed(showError)
    expect(happened).toEqual(["small window opened"])
    expect(windows.open).toBe(0)
  })
})

describe("what the small window shows", () => {
  beforeEach(() => {
    opened.length = 0
  })

  const only = () => {
    const [window] = opened
    if (!window) throw new Error("no window opened")
    return window
  }

  it("is the static page with the words it is given, under the title it is given", () => {
    openStartingWindow("/dist", { title: "Mozaic Dev", ...GETTING_READY })
    expect(only().options).toMatchObject({ title: "Mozaic Dev", show: false })
    expect(only().options.webPreferences).not.toHaveProperty("preload")
    expect(only().page).toEqual([
      "/dist/starting.html",
      {
        query: {
          message: "Getting Mozaic ready",
          detail: "The first start after an update can take a few minutes.",
        },
      },
    ])
  })

  it("keeps its title when the page has one of its own", () => {
    openStartingWindow("/dist", { title: "Mozaic Dev", ...GETTING_READY })
    const preventDefault = vi.fn()
    only().heard.get("page-title-updated")?.({ preventDefault })
    expect(preventDefault).toHaveBeenCalledTimes(1)
  })

  it("is shown once it is drawn", () => {
    openStartingWindow("/dist", { title: "Mozaic", ...GETTING_READY })
    expect(only().shown).not.toHaveBeenCalled()
    only().heard.get("ready-to-show")?.()
    expect(only().shown).toHaveBeenCalledTimes(1)
  })
})
