const fs = require("node:fs")
const { app, BrowserWindow } = require("electron")

const [svgPath, pngPath, size = "1024"] = process.argv.slice(2)
const pixels = Number(size)

app.disableHardwareAcceleration()

app.whenReady().then(async () => {
  const window = new BrowserWindow({
    show: false,
    width: pixels,
    height: pixels,
    useContentSize: true,
    transparent: true,
    frame: false,
    webPreferences: { offscreen: true },
  })
  const svg = Buffer.from(fs.readFileSync(svgPath)).toString("base64")
  const page = `<html><body style="margin:0;background:transparent"><img src="data:image/svg+xml;base64,${svg}" width="${pixels}" height="${pixels}"></body></html>`
  await window.loadURL(`data:text/html;base64,${Buffer.from(page).toString("base64")}`)
  await window.webContents.executeJavaScript("document.images[0].decode()")
  await new Promise((resolve) => setTimeout(resolve, 1000))
  const image = await window.webContents.capturePage()
  fs.writeFileSync(pngPath, image.resize({ width: pixels, height: pixels, quality: "best" }).toPNG())
  app.quit()
})
