const { app, BrowserWindow, ipcMain, Notification } = require("electron")
const fs = require("node:fs")
const path = require("node:path")

const outDir = path.join(__dirname, "..", "out")
const scenario = process.env.MOZAIC_SCENARIO_PHASE

app.whenReady().then(() => {
  const win = new BrowserWindow({
    width: 1100,
    height: 820,
    show: false,
    backgroundColor: "#232634",
    title: "Mozaic spike",
    titleBarStyle: "hiddenInset",
    webPreferences: { preload: path.join(__dirname, "preload.cjs"), backgroundThrottling: false },
  })
  win.webContents.on("console-message", (event) => console.log(`[renderer ${event.level}] ${event.message}`))
  win.once("ready-to-show", () => (scenario ? win.showInactive() : win.show()))
  ipcMain.handle("snap", async (_event, name) => {
    fs.mkdirSync(outDir, { recursive: true })
    const image = await win.webContents.capturePage()
    fs.writeFileSync(path.join(outDir, `${name}.png`), image.toPNG())
  })
  ipcMain.on("quit", () => app.quit())
  ipcMain.on("notify", (_event, { title, body }) => {
    if (win.isFocused()) return
    const notification = new Notification({ title, body })
    notification.on("click", () => {
      win.show()
      win.focus()
    })
    notification.show()
    app.dock?.bounce("informational")
  })
  win.loadFile(path.join(__dirname, "index.html"), { query: scenario ? { scenario } : {} })
})

app.on("window-all-closed", () => app.quit())
