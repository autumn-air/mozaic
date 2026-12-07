import { contextBridge, ipcRenderer, webFrame } from "electron"
import type { Edit } from "../main/edits.ts"
import type { HelpItem } from "../main/help.ts"
import type { ZoomWay } from "../main/zooming.ts"

const ACTIVE_EVENTS = ["keydown", "pointerdown", "dragstart"] as const

const ACTIVE_EVERY_MS = 1000

let toldAt = 0

const tellActive = () => {
  const now = Date.now()
  if (now - toldAt < ACTIVE_EVERY_MS) return
  toldAt = now
  ipcRenderer.send("active")
}

for (const name of ACTIVE_EVENTS) window.addEventListener(name, tellActive, { capture: true, passive: true })

window.addEventListener(
  "pointermove",
  (event) => {
    if (event.buttons !== 0) tellActive()
  },
  { capture: true, passive: true },
)

ipcRenderer.on("daemon", (event) => window.postMessage("daemon", "*", event.ports))
ipcRenderer.on("daemon-restarting", () => window.postMessage("daemon-restarting", "*"))
ipcRenderer.on("daemon-lost", () => window.postMessage("daemon-lost", "*"))
ipcRenderer.on("menu", (_, command: string) => window.postMessage({ menu: command }, "*"))

contextBridge.exposeInMainWorld("mozaic", {
  reconnect: () => ipcRenderer.send("reconnect"),
  notify: (title: string, body: string, bounce: boolean) => ipcRenderer.send("notify", title, body, bounce),
  chooseFile: (what: "file" | "folder"): Promise<string | null> => ipcRenderer.invoke("choose-file", what),
  edit: (action: Edit) => ipcRenderer.send("edit", action),
  webPage: (id: number, outside: string) => ipcRenderer.send("web-page", id, outside),
  webHasHistory: (key: string): boolean => ipcRenderer.sendSync("web-has-history", key),
  webKeep: (id: number, key: string, restore: boolean): Promise<void> =>
    ipcRenderer.invoke("web-keep", id, key, restore),
  webSave: (id: number, key: string) => ipcRenderer.send("web-save", id, key),
  webLive: (streams: readonly string[]) => ipcRenderer.send("web-live", streams),
  pageText: (id: number): Promise<string> => ipcRenderer.invoke("page-text", id),
  shortcuts: (chosen: Readonly<Record<string, string>>) => ipcRenderer.send("shortcuts", chosen),
  helpItems: (items: readonly HelpItem[]) => ipcRenderer.send("help-items", items),
  zoom: () => webFrame.getZoomFactor(),
  zoomWindow: (way: ZoomWay) => ipcRenderer.send("zoom-window", way),
})
