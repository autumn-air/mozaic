import { useAtomValue } from "@effect/atom-react"
import { useEffect, useRef } from "react"
import type { ZoomWay } from "../main/zooming.ts"
import { windowTextAtom } from "./atoms.ts"
import { setWindowTextSize, zoomWindow } from "./bridge.ts"
import { useMenuCommands } from "./menu.ts"
import { zoomPage } from "./pageZoom.ts"
import { kept } from "./panelsKept.ts"
import { isTextSizeCommand, panelOf, resized, type TextSizeCommand } from "./textSize.ts"
import { panelOfPage, viewInside } from "./webPark.ts"

let held: string | null | undefined

const hold = (event: Event) => {
  held = panelOf(event.target) ?? panelOfPage(event.target)
}

addEventListener("pointerdown", hold, true)

addEventListener("focusin", hold, true)

const stillShown = (panel: string) => document.querySelector(`[data-panel="${CSS.escape(panel)}"]`) !== null

const WINDOW_CHROME =
  "aside, nav, [role=dialog], [role=complementary], [role=navigation], [role=banner], [role=tablist]"

const canvasFocus = () => {
  const active = document.activeElement
  if (active?.closest(WINDOW_CHROME) && !active.closest(".tp")) return null
  return document.querySelector(".tp.focused[data-panel]")?.getAttribute("data-panel") ?? null
}

const focusedPanel = () => {
  if (held !== null && held !== undefined && stillShown(held)) return held
  return canvasFocus()
}

const WINDOW_WAYS: Readonly<Record<TextSizeCommand, ZoomWay>> = {
  "zoom-in": "in",
  "zoom-out": "out",
  "zoom-reset": "reset",
}

export const useWindowTextSize = () => {
  const percent = useAtomValue(windowTextAtom)
  const applied = useRef(false)
  useEffect(() => {
    if (percent === 100 && !applied.current) return
    applied.current = true
    setWindowTextSize(percent / 100)
  }, [percent])
}

export const useTextSizeCommands = () =>
  useMenuCommands((command) => {
    if (!isTextSizeCommand(command)) return
    const panel = focusedPanel()
    if (panel === null) return zoomWindow(WINDOW_WAYS[command])
    const frame = document.querySelector(`[data-panel="${CSS.escape(panel)}"]`)
    const page = frame && viewInside(frame)
    if (page) return zoomPage(page, command)
    kept.remember(panel, { scale: resized(kept.recall(panel).scale ?? 1, command) })
  })
