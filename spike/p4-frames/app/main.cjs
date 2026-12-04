const { app, BrowserWindow, ipcMain } = require("electron")
const fs = require("node:fs")
const path = require("node:path")

const outDir = path.join(__dirname, "..", "out")
const scenario = Boolean(process.env.MOZAIC_P4_SCENARIO)

app.whenReady().then(() => {
  const win = new BrowserWindow({
    width: 1100,
    height: 760,
    show: false,
    backgroundColor: "#eff1f5",
    title: "Mozaic P4",
    webPreferences: { preload: path.join(__dirname, "preload.cjs"), backgroundThrottling: false },
  })
  win.once("ready-to-show", () => (scenario ? win.showInactive() : win.show()))
  ipcMain.handle("snap", async (_event, name) => {
    const image = await win.webContents.capturePage()
    fs.writeFileSync(path.join(outDir, `${name}.png`), image.toPNG())
  })
  ipcMain.on("quit", () => app.quit())
  win.loadFile(path.join(__dirname, "index.html"), { query: scenario ? { scenario: "1" } : {} })
})

app.on("window-all-closed", () => app.quit())
