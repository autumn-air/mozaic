const { contextBridge, ipcRenderer, shell } = require("electron")

contextBridge.exposeInMainWorld("mozaic", {
  snap: (name) => ipcRenderer.invoke("snap", name),
  quit: () => ipcRenderer.send("quit"),
  notify: (title, body) => ipcRenderer.send("notify", { title, body }),
  openExternal: (url) => (/^https?:\/\//.test(url) ? shell.openExternal(url) : undefined),
})
