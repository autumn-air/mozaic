const { contextBridge, ipcRenderer } = require("electron")

contextBridge.exposeInMainWorld("mozaic", {
  snap: (name) => ipcRenderer.invoke("snap", name),
  quit: () => ipcRenderer.send("quit"),
})
