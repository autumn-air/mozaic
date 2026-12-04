import { contextBridge, ipcRenderer, webFrame } from "electron"
import type { Edit } from "../main/edits.ts"
import type { HelpItem } from "../main/help.ts"

ipcRenderer.on("daemon", (event) => window.postMessage("daemon", "*", event.ports))
ipcRenderer.on("daemon-lost", () => window.postMessage("daemon-lost", "*"))
ipcRenderer.on("menu", (_, command: string) => window.postMessage({ menu: command }, "*"))

contextBridge.exposeInMainWorld("mozaic", {
  reconnect: () => ipcRenderer.send("reconnect"),
  notify: (title: string, body: string, bounce: boolean) => ipcRenderer.send("notify", title, body, bounce),
  chooseFile: (what: "file" | "folder"): Promise<string | null> => ipcRenderer.invoke("choose-file", what),
  edit: (action: Edit) => ipcRenderer.send("edit", action),
  webPage: (id: number, outside: string) => ipcRenderer.send("web-page", id, outside),
  pageText: (id: number): Promise<string> => ipcRenderer.invoke("page-text", id),
  shortcuts: (chosen: Readonly<Record<string, string>>) => ipcRenderer.send("shortcuts", chosen),
  helpItems: (items: readonly HelpItem[]) => ipcRenderer.send("help-items", items),
  zoom: () => webFrame.getZoomFactor(),
})
