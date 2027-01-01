import path from "node:path"
import { BrowserWindow } from "electron"

const SHOWS_AFTER_MS = 10_000

const SIZE = { width: 400, height: 110 }

export type Words = { readonly message: string; readonly detail: string }

export const GETTING_READY: Words = {
  message: "Getting Mozaic ready",
  detail: "The first start after an update can take a few minutes.",
}

type SmallWindow = {
  readonly once: (event: "closed", listener: () => void) => unknown
  readonly hide: () => void
  readonly destroy: () => void
}

type Opening = {
  readonly open: () => SmallWindow
  readonly anyOpen: () => boolean
  readonly test: boolean
  readonly afterMs?: number
}

export const openStartingWindow = (dist: string, { title, message, detail }: Words & { readonly title: string }) => {
  const window = new BrowserWindow({
    ...SIZE,
    useContentSize: true,
    show: false,
    resizable: false,
    maximizable: false,
    fullscreenable: false,
    title,
    webPreferences: {
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
    },
  })
  window.on("page-title-updated", (event) => event.preventDefault())
  window.once("ready-to-show", () => window.show())
  window.loadFile(path.join(dist, "starting.html"), { query: { message, detail } }).catch(() => {})
  return window
}

export const startingWindow = ({ open, anyOpen, test, afterMs = SHOWS_AFTER_MS }: Opening) => {
  let waiting: ReturnType<typeof setTimeout> | undefined
  let small: SmallWindow | undefined
  let closed = false

  const show = () => {
    if (anyOpen()) return
    small = open()
    small.once("closed", () => {
      closed = true
    })
  }

  const answered = () => clearTimeout(waiting)

  const begun = () => {
    answered()
    if (!test && small === undefined) waiting = setTimeout(show, afterMs)
  }

  const ready = (openReal: () => void) => {
    answered()
    if (closed) return
    openReal()
    small?.destroy()
  }

  const failed = (showError: () => void) => {
    answered()
    if (closed) return
    small?.hide()
    showError()
    small?.destroy()
  }

  return { begun, answered, ready, failed }
}
