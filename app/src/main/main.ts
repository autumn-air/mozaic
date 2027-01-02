import { randomUUID } from "node:crypto"
import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { Effect } from "effect"
import {
  app,
  BrowserWindow,
  dialog,
  type Event,
  ipcMain,
  Menu,
  MessageChannelMain,
  Notification,
  type Session,
  screen,
  session,
  shell,
  type WebContents,
  webContents,
} from "electron"
import type { OpensOutside } from "../generated/mozaic_ui.ts"
import { type Bounds, keepOnScreen, MIN_SIZE, readBounds, writeBounds } from "./bounds.ts"
import { ensureDaemon, mozaicBeside, place, reconnectWhenBack, type Starting, stopDaemon } from "./daemon.ts"
import { isEdit } from "./edits.ts"
import { type Fitted, fitted } from "./fitPicture.ts"
import { type HelpItem, isHelpItems } from "./help.ts"
import { childEnv, ownEnv } from "./identity.ts"
import { settleFolders } from "./identityFiles.ts"
import { opensOutside } from "./links.ts"
import { isMenuLists, type MenuLists, NO_LISTS } from "./menuLists.ts"
import { menuTemplate } from "./menus.ts"
import { openedByNotification } from "./notificationClick.ts"
import { pageKey } from "./pageKeys.ts"
import { PAGE_THREADS, TINT_CSS } from "./pageThreads.ts"
import { permissionAllowed } from "./permissions.ts"
import {
  discard,
  type Fits,
  type Hidden,
  hiddenQuery,
  hiddenSize,
  isBox,
  isHidden,
  oneX,
  pictureFolder,
  wholePixels,
  written,
} from "./pictures.ts"
import { relay } from "./relay.ts"
import { type Fingerprint, nextStep, readFingerprint, watchBuilds } from "./reload.ts"
import { lookAtSetup } from "./setup.ts"
import { isShortcuts, type Shortcuts } from "./shortcuts.ts"
import { GETTING_READY, openStartingWindow, startingWindow } from "./startingWindow.ts"
import {
  daemonStopAttempts,
  daemonWaitAttempts,
  isTestWindow,
  leftBehind,
  listProcesses,
  whenLauncherGone,
  windowVisibility,
} from "./testWindow.ts"
import { type Newer, newerDialog } from "./version.ts"
import { isOutside, leaves, PAGE_TEXT, restoringKey, STEPPING, STEPPING_WORLD, WEB_SESSION } from "./web.ts"
import { forgetOutside, recall, remember } from "./webHistory.ts"
import { isTextFactor, isZoomWay, zoomedLevel } from "./zooming.ts"

const appPath = app.isPackaged ? app.getAppPath() : fs.realpathSync(app.getAppPath())
const dist = path.join(appPath, "dist")
const folders = settleFolders(process.env, app.isPackaged)
const env = childEnv(process.env, folders)
const testWindow = isTestWindow(ownEnv(process.env, folders))
app.setName(folders.name)
const daemon = { ...place(appPath, folders, process.env, app.isPackaged ? process.resourcesPath : null), env }
app.setPath("userData", daemon.profile)

const stopLeftBehind = () => {
  for (const pid of leftBehind(path.dirname(daemon.socket), listProcesses(), process.pid)) {
    try {
      process.kill(pid, "SIGKILL")
    } catch {}
  }
}

const quitWithLauncher = () =>
  whenLauncherGone(
    process.ppid,
    () => process.ppid,
    () =>
      Effect.runPromise(stopDaemon(daemon).pipe(Effect.ignore)).finally(() => {
        stopLeftBehind()
        app.quit()
      }),
  )

if (testWindow) {
  app.dock?.hide()
  quitWithLauncher()
}

const RECHECK_MS = 1000

const activity = new Map<number, number>()

const touched = (page: WebContents) => activity.set((page.hostWebContents ?? page).id, Date.now())

let loaded: Fingerprint | null = readFingerprint(dist)
let waiting: ReturnType<typeof setInterval> | undefined

const quietMoments = () =>
  BrowserWindow.getAllWindows().map((window) => ({
    now: Date.now(),
    lastActive: activity.get(window.webContents.id) ?? 0,
    focused: window.isFocused(),
  }))

const reloadWhenQuiet = () => {
  if (waiting !== undefined || loaded === null) return
  const check = () => {
    const now = readFingerprint(dist)
    const step = loaded === null ? "drop" : nextStep(loaded, now, quietMoments())
    if (step === "wait") return
    clearInterval(waiting)
    waiting = undefined
    if (step === "restart") {
      app.relaunch()
      app.quit()
      return
    }
    if (step !== "reload") return
    loaded = now
    for (const window of BrowserWindow.getAllWindows()) window.webContents.reload()
  }
  waiting = setInterval(check, RECHECK_MS)
  check()
}

if (!app.isPackaged && !testWindow) watchBuilds(appPath, reloadWhenQuiet)

const SAVE_BOUNDS_MS = 500

const keepBounds = (window: BrowserWindow) => {
  let saving: ReturnType<typeof setTimeout> | undefined
  const save = () => {
    clearTimeout(saving)
    if (window.isDestroyed() || window.isMinimized() || window.isFullScreen()) return
    writeBounds(daemon.profile, window.getBounds())
  }
  const later = () => {
    clearTimeout(saving)
    saving = setTimeout(save, SAVE_BOUNDS_MS)
  }
  window.on("move", later)
  window.on("resize", later)
  window.on("close", save)
}

const savedBounds = (): Partial<Bounds> =>
  keepOnScreen(
    readBounds(daemon.profile),
    screen.getAllDisplays().map((display) => display.workArea),
  )

const openWindow = () => {
  const { showWhenReady, backgroundThrottling, ...visibility } = windowVisibility(testWindow)
  const window = new BrowserWindow({
    ...savedBounds(),
    minWidth: MIN_SIZE.width,
    minHeight: MIN_SIZE.height,
    ...visibility,
    backgroundColor: "#232634",
    title: folders.name,
    titleBarStyle: "hiddenInset",
    webPreferences: {
      preload: path.join(dist, "preload.cjs"),
      webviewTag: true,
      backgroundThrottling,
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
    },
  })
  let stop = () => {}
  let cancelReconnect = () => {}
  const reload = () => {
    if (!window.isDestroyed()) window.webContents.reload()
  }
  const lost = () => {
    if (!window.isDestroyed()) window.webContents.send("daemon-lost")
  }
  const checkThenReload = () =>
    started(reload, (error) => {
      showNotStarted(error)
      lost()
    })
  const reconnecting = () => {
    cancelReconnect()
    window.webContents.send("daemon-restarting")
    cancelReconnect = reconnectWhenBack(daemon.socket, {
      back: app.isPackaged ? checkThenReload : reload,
      gaveUp: lost,
    })
  }
  window.webContents.on("did-finish-load", () => {
    cancelReconnect()
    stop()
    const { port1, port2 } = new MessageChannelMain()
    stop = relay(daemon.socket, port1, reconnecting)
    window.webContents.postMessage("daemon", null, [port2])
  })
  window.webContents.on("will-navigate", (event, url) => {
    event.preventDefault()
    if (opensOutside(url)) shell.openExternal(url)
  })
  window.webContents.setWindowOpenHandler(({ url }) => {
    if (opensOutside(url)) shell.openExternal(url)
    return { action: "deny" }
  })
  window.on("page-title-updated", (event) => event.preventDefault())
  keepBounds(window)
  window.on("closed", () => {
    cancelReconnect()
    stop()
  })
  if (showWhenReady) window.once("ready-to-show", () => window.show())
  window.loadFile(path.join(dist, "index.html"), { query: { home: os.homedir() } })
}

const menuCommand = (command: string) => (_: unknown, window: unknown) =>
  (window instanceof BrowserWindow ? window : BrowserWindow.getFocusedWindow())?.webContents.send("menu", command)

let shortcuts: Shortcuts = {}

let help: readonly HelpItem[] = []

let lists: MenuLists = NO_LISTS

const buildMenu = () =>
  Menu.setApplicationMenu(
    Menu.buildFromTemplate([
      ...menuTemplate(
        { name: app.name, shortcuts, lists, help },
        {
          run: menuCommand,
          open: (url) => () => {
            if (opensOutside(url)) shell.openExternal(url)
          },
        },
      ),
    ]),
  )

buildMenu()

ipcMain.on("shortcuts", (_, chosen: unknown) => {
  if (!isShortcuts(chosen)) return
  shortcuts = chosen
  buildMenu()
})

ipcMain.on("menu-lists", (_, chosen: unknown) => {
  if (!isMenuLists(chosen)) return
  lists = chosen
  buildMenu()
})

ipcMain.handle("setup-check", () => lookAtSetup(mozaicBeside(daemon.binary), env))

ipcMain.on("help-items", (_, items: unknown) => {
  if (!isHelpItems(items)) return
  help = items
  buildMenu()
})

const outsides = new Map<number, OpensOutside>()

const findingPages = new Set<number>()

ipcMain.on("page-finding", (_, id: unknown, finding: unknown) => {
  if (typeof id !== "number") return
  if (finding === true) findingPages.add(id)
  else findingPages.delete(id)
})

let restoring: string | undefined

const showing = (page: WebContents) => {
  page.setWindowOpenHandler(({ url }) => {
    if (opensOutside(url)) shell.openExternal(url)
    return { action: "deny" }
  })
  page.on("before-input-event", (event, input) => {
    const key = pageKey(input, findingPages.has(page.id))
    if (key === null) return
    event.preventDefault()
    page.hostWebContents?.send("page-key", page.id, key)
  })
  const leaving = (details: Event<{ url: string; isMainFrame: boolean }>) => {
    if (!details.isMainFrame || !leaves(outsides.get(page.id) ?? "newWindows", page.getURL(), details.url)) return
    details.preventDefault()
    if (opensOutside(details.url)) shell.openExternal(details.url)
  }
  page.on("will-navigate", leaving)
  page.on("will-redirect", leaving)
  page.on("dom-ready", () => page.executeJavaScriptInIsolatedWorld(STEPPING_WORLD, [{ code: STEPPING }]))
  page.once("destroyed", () => {
    outsides.delete(page.id)
    findingPages.delete(page.id)
  })
}

app.on("web-contents-created", (_, contents) => {
  contents.on("before-input-event", () => touched(contents))
  contents.on("will-attach-webview", (event, preferences, params) => {
    delete preferences.preload
    delete params.allowpopups
    delete params.webpreferences
    preferences.nodeIntegration = false
    preferences.contextIsolation = true
    preferences.sandbox = true
    params.partition = WEB_SESSION
    const key = restoringKey(params.src ?? "")
    if (key !== undefined && recall(key)) {
      restoring = key
      params.src = ""
    } else if (!opensOutside(params.src ?? "")) event.preventDefault()
  })
  contents.on("did-attach-webview", (_, page) => {
    showing(page)
    const history = restoring === undefined ? undefined : recall(restoring)
    restoring = undefined
    if (history) page.navigationHistory.restore({ entries: [...history.entries], index: history.index }).catch(() => {})
  })
})

ipcMain.on("active", (event) => touched(event.sender))

ipcMain.on("web-page", (_, id: unknown, outside: unknown) => {
  if (typeof id === "number" && isOutside(outside)) outsides.set(id, outside)
})

const SAVE_EVERY_MS = 1500

const savedPages = new Map<number, string>()

const saveHistory = (id: number, key: string) => {
  const page = webContents.fromId(id)
  if (!page || page.isDestroyed()) return
  const { navigationHistory } = page
  remember(key, navigationHistory.getAllEntries(), navigationHistory.getActiveIndex())
}

setInterval(() => {
  for (const [id, key] of savedPages) saveHistory(id, key)
}, SAVE_EVERY_MS)

ipcMain.on("web-has-history", (event, key: unknown) => {
  event.returnValue = typeof key === "string" && recall(key) !== undefined
})

ipcMain.on("web-keep", (_, id: unknown, key: unknown) => {
  if (typeof id !== "number" || typeof key !== "string") return
  const page = webContents.fromId(id)
  if (!page || page.isDestroyed()) return
  savedPages.set(id, key)
  page.once("destroyed", () => savedPages.delete(id))
})

ipcMain.on("web-save", (_, id: unknown, key: unknown) => {
  if (typeof id === "number" && typeof key === "string") saveHistory(id, key)
})

ipcMain.on("web-live", (_, streams: unknown) => {
  if (Array.isArray(streams))
    forgetOutside(new Set(streams.filter((stream): stream is string => typeof stream === "string")))
})

ipcMain.handle("page-text", async (_, id: unknown) => {
  const page = typeof id === "number" && outsides.has(id) ? webContents.fromId(id) : undefined
  if (!page) return ""
  const text: unknown = await page.executeJavaScriptInIsolatedWorld(STEPPING_WORLD, [{ code: PAGE_TEXT }])
  return typeof text === "string" ? text : ""
})

const tintedPages = new Set<number>()

ipcMain.handle("page-threads", async (_, id: unknown, quotes: unknown, open: unknown) => {
  const page = typeof id === "number" && outsides.has(id) ? webContents.fromId(id) : undefined
  const asked = Array.isArray(quotes) && quotes.every((quote) => typeof quote === "string")
  if (!page || page.isDestroyed() || !asked) return []
  const shown = Array.isArray(open) ? open.filter((index): index is string => typeof index === "string") : []
  if (!tintedPages.has(id as number)) {
    tintedPages.add(id as number)
    page.once("destroyed", () => tintedPages.delete(id as number))
    await page.insertCSS(TINT_CSS)
  }
  const found: unknown = await page.executeJavaScriptInIsolatedWorld(STEPPING_WORLD, [
    { code: PAGE_THREADS({ quotes: quotes as string[], open: shown }) },
  ])
  return Array.isArray(found) ? found : []
})

const restartRebuilt = Effect.promise(() =>
  testWindow
    ? Promise.resolve({ response: 0 })
    : dialog.showMessageBox({
        type: "question",
        message: "Mozaic's daemon is older than this build",
        detail:
          "Restart it to run the new one. Terminals keep running and Claude's sessions pick up where they were, but a turn Claude is in the middle of stops.",
        buttons: ["Restart", "Keep the running one"],
        defaultId: 0,
        cancelId: 1,
      }),
).pipe(Effect.map(({ response }) => response === 0))

const openBesideNewer = (found: Newer) =>
  Effect.promise(() =>
    testWindow
      ? Promise.resolve({ response: 1 })
      : dialog.showMessageBox({
          type: "warning",
          ...newerDialog(found),
          buttons: ["Quit", "Open Anyway"],
          defaultId: 0,
          cancelId: 0,
        }),
  ).pipe(Effect.map(({ response }) => response === 1))

const showNotStarted = ({ message }: Error) => {
  if (testWindow) console.error("Mozaic couldn't start its daemon", message)
  else dialog.showErrorBox("Mozaic couldn't start its daemon", message)
}

const daemonWaits = { start: daemonWaitAttempts(testWindow), stop: daemonStopAttempts(testWindow) }

const started = (then: () => void, failed: (error: Error) => void = showNotStarted, starting?: Starting) =>
  Effect.runPromise(
    ensureDaemon(daemon, { restart: restartRebuilt, newer: openBesideNewer }, daemonWaits, starting).pipe(
      Effect.match({ onSuccess: (opening) => (opening === "quit" ? app.quit() : then()), onFailure: failed }),
    ),
  )

const openWhenStarted = () => {
  const starting = startingWindow({
    open: () => openStartingWindow(dist, { title: app.name, ...GETTING_READY }),
    anyOpen: () => BrowserWindow.getAllWindows().length > 0,
    test: testWindow,
  })
  return started(
    () => starting.ready(openWindow),
    (error) => starting.failed(() => showNotStarted(error)),
    starting,
  )
}

ipcMain.on("reconnect", (event) => started(() => event.sender.reload()))

ipcMain.handle("is-folder", (_, folder: unknown) =>
  typeof folder === "string"
    ? fs.promises.stat(folder).then(
        (found) => found.isDirectory(),
        () => false,
      )
    : false,
)

ipcMain.handle("choose-file", async (event, what: unknown) => {
  const window = BrowserWindow.fromWebContents(event.sender)
  const options = { properties: [what === "folder" ? ("openDirectory" as const) : ("openFile" as const)] }
  const chosen = await (window ? dialog.showOpenDialog(window, options) : dialog.showOpenDialog(options))
  return chosen.canceled ? null : (chosen.filePaths[0] ?? null)
})

const pictures = pictureFolder(daemon.profile)

const kept = (made: Fitted): Fits =>
  "problem" in made ? made : { path: written(pictures, made.bytes, made.extension, randomUUID()) }

ipcMain.handle("keep-picture", (_, bytes: unknown): Fits => {
  if (!(bytes instanceof Uint8Array)) return { problem: "That isn't a picture" }
  return kept(fitted(bytes))
})

ipcMain.handle("fit-picture", async (_, file: unknown): Promise<Fits> => {
  if (typeof file !== "string") return { problem: "That isn't a picture" }
  try {
    return kept(fitted(await fs.promises.readFile(file)))
  } catch {
    return { problem: `Couldn't read ${path.basename(file)}` }
  }
})

ipcMain.handle("capture-panel", async (event, box: unknown): Promise<Fits> => {
  if (!isBox(box)) return { problem: "There's no panel to take a picture of" }
  const zoom = event.sender.getZoomFactor()
  const image = await event.sender.capturePage(wholePixels(box, zoom))
  if (image.isEmpty()) return { problem: "The window gave back an empty picture" }
  const shown = wholePixels(box, zoom)
  return kept(fitted(atOneX(image, shown).toPNG()))
})

const atOneX = (image: Electron.NativeImage, shown: { width: number; height: number }) => {
  const target = oneX(image.getSize(), shown)
  return target === null ? image : image.resize({ ...target, quality: "best" })
}

const HIDDEN_READY_MS = 10_000

const hiddenReady = new Map<number, () => void>()

ipcMain.on("hidden-ready", (event) => hiddenReady.get(event.sender.id)?.())

const drawnHidden = (window: BrowserWindow) =>
  new Promise<void>((resolve) => {
    const id = window.webContents.id
    const done = () => {
      clearTimeout(giveUp)
      hiddenReady.delete(id)
      resolve()
    }
    const giveUp = setTimeout(done, HIDDEN_READY_MS)
    hiddenReady.set(id, done)
  })

const openHidden = (hidden: Hidden) => {
  const window = new BrowserWindow({
    show: false,
    paintWhenInitiallyHidden: true,
    useContentSize: true,
    frame: false,
    width: Math.round(hidden.width),
    height: Math.round(hidden.height),
    backgroundColor: "#232634",
    webPreferences: {
      preload: path.join(dist, "preload.cjs"),
      backgroundThrottling: false,
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
    },
  })
  let stop = () => {}
  window.webContents.on("did-finish-load", () => {
    stop()
    const { port1, port2 } = new MessageChannelMain()
    stop = relay(daemon.socket, port1, () => {})
    window.webContents.postMessage("daemon", null, [port2])
  })
  window.on("closed", () => stop())
  const drawn = drawnHidden(window)
  const loaded = new Promise<void>((resolve) => window.webContents.once("did-finish-load", () => resolve()))
  window.loadFile(path.join(dist, "index.html"), { query: hiddenQuery(hidden, os.homedir()) })
  return { window, drawn, loaded }
}

const capturedHidden = async (hidden: Hidden): Promise<Fits> => {
  const { window, drawn, loaded } = openHidden(hidden)
  try {
    await loaded
    const { width, height } = hiddenSize(hidden, window.webContents.getZoomFactor())
    window.setContentSize(width, height)
    await drawn
    const image = await window.webContents.capturePage()
    return image.isEmpty()
      ? { problem: "The window gave back an empty picture" }
      : kept(fitted(atOneX(image, { width, height }).toPNG()))
  } finally {
    window.destroy()
  }
}

ipcMain.handle("capture-hidden", async (_, hidden: unknown): Promise<Fits> => {
  if (!isHidden(hidden)) return { problem: "There's no panel to take a picture of" }
  return capturedHidden(hidden)
})

ipcMain.on("discard-picture", (_, file: unknown) => {
  if (typeof file === "string") discard(pictures, file)
})

ipcMain.on("zoom-window", (event, way: unknown) => {
  if (isZoomWay(way)) event.sender.setZoomLevel(zoomedLevel(event.sender.getZoomLevel(), way))
})

ipcMain.on("window-text-size", (event, factor: unknown) => {
  if (isTextFactor(factor)) event.sender.setZoomFactor(factor)
})

ipcMain.on("edit", (event, action: unknown) => {
  if (isEdit(action)) event.sender[action]()
})

ipcMain.on("notify", (event, title: string, body: string, bounce: unknown) => {
  const window = BrowserWindow.fromWebContents(event.sender)
  if (testWindow || !window || window.isFocused()) return
  const notification = new Notification({ title, body })
  notification.on("click", () => openedByNotification(window))
  notification.show()
  if (bounce !== false) app.dock?.bounce("informational")
})

const limitPermissions = (target: Session, own: boolean) => {
  target.setPermissionRequestHandler((_, permission, done) => done(permissionAllowed(permission, own)))
  target.setPermissionCheckHandler((_, permission) => permissionAllowed(permission, own))
}

app.whenReady().then(() => {
  limitPermissions(session.defaultSession, true)
  limitPermissions(session.fromPartition(WEB_SESSION), false)
  return openWhenStarted().then(() => {
    if (BrowserWindow.getAllWindows().length === 0) app.quit()
  })
})

app.on("window-all-closed", () => app.quit())
