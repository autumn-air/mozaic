import type { WebviewTag } from "electron"
import { opensOutside } from "../main/links.ts"
import { restoringSrc, WEB_SESSION } from "../main/web.ts"
import { webHasHistory, webKeep, webLive, webSave } from "./bridge.ts"
import { type Follower, follower, type Namer, namer } from "./followPage.ts"
import { applyZoom } from "./pageZoom.ts"
import { type Box, boxAround, clipOf, keepsDrawing, stale, stylesOf, visibleParts } from "./webPlace.ts"

export type Kept = {
  readonly key: string
  readonly shown: WebviewTag
  readonly restoring: boolean
  slot: HTMLElement | null
  attached: boolean
  applied: string
  styled: string
  clippers: readonly Element[] | null
  tell: ((url: string) => void) | null
  readonly following: Follower
  named: ((title: string) => void) | null
  readonly naming: Namer
}

const OCCLUSION_EVERY = 4

const kept = new Map<string, Kept>()
let layer: HTMLElement | null = null
let frame = 0
let frames = 0

const layerOf = () => {
  if (layer) return layer
  layer = document.createElement("div")
  layer.className = "web-layer"
  document.body.append(layer)
  return layer
}

const webview = (url: string) => {
  const shown = document.createElement("webview")
  shown.setAttribute("allowpopups", "")
  shown.setAttribute("partition", WEB_SESSION)
  shown.className = "web-view"
  shown.src = url
  return shown
}

const boxOf = ({ left, top, right, bottom }: DOMRect): Box => ({ left, top, right, bottom })

const clippersOf = (slot: HTMLElement) => {
  const around: Element[] = []
  for (let up = slot.parentElement; up; up = up.parentElement) {
    const { overflowX, overflowY } = getComputedStyle(up)
    if (overflowX !== "visible" || overflowY !== "visible") around.push(up)
  }
  return around
}

const clipsOf = (entry: Kept, slot: HTMLElement, refresh: boolean) => {
  if (refresh || entry.clippers === null) entry.clippers = clippersOf(slot)
  return entry.clippers.map((up) => boxOf(up.getBoundingClientRect()))
}

const stackOf = (panel: Element) => Number((panel as HTMLElement).style.zIndex) || 0

const above = (panel: Element, other: Element) => {
  const [mine, theirs] = [stackOf(panel), stackOf(other)]
  if (mine !== theirs) return theirs > mine
  return Boolean(panel.compareDocumentPosition(other) & Node.DOCUMENT_POSITION_FOLLOWING)
}

const overlayBoxes = () =>
  [...document.querySelectorAll(".overlay > *")].flatMap((each) =>
    each.matches("[data-scrim]") ? [...each.children] : [each],
  )

const ON_CANVAS = ".tp, section.diagram"

const coverOf = (each: Element): Box | null =>
  each.matches("section.diagram")
    ? boxAround([...each.children].map((part) => boxOf(part.getBoundingClientRect())))
    : boxOf(each.getBoundingClientRect())

const coversOf = (slot: HTMLElement, clip: Box) => {
  const panel = slot.closest(".tp")
  const panels = panel
    ? [...document.querySelectorAll(ON_CANVAS)].filter((other) => other !== panel && above(panel, other))
    : []
  return [...panels, ...overlayBoxes()]
    .flatMap((each) => coverOf(each) ?? [])
    .filter(
      (cover) =>
        cover.left < clip.right && cover.right > clip.left && cover.top < clip.bottom && cover.bottom > clip.top,
    )
}

const hide = (entry: Kept) => {
  if (entry.styled === "hidden") return
  entry.styled = "hidden"
  entry.shown.style.visibility = "hidden"
  entry.shown.style.pointerEvents = "none"
}

const draw = (entry: Kept) => {
  const { slot, shown } = entry
  if (!slot?.isConnected) return hide(entry)
  const rect = slot.getBoundingClientRect()
  const layout = { w: slot.offsetWidth, h: slot.offsetHeight }
  if (layout.w === 0 || layout.h === 0 || rect.width === 0) return hide(entry)
  const box = boxOf(rect)
  const checking = frames % OCCLUSION_EVERY === 0
  const clip = clipOf(box, clipsOf(entry, slot, checking))
  if (!clip) return hide(entry)
  const parts = visibleParts(clip, coversOf(slot, clip))
  if (parts.length === 0) return hide(entry)
  const styles = stylesOf(box, layout, parts)
  const next = JSON.stringify(styles)
  if (entry.styled === next) return
  entry.styled = next
  Object.assign(shown.style, styles, { visibility: "visible", pointerEvents: "" })
}

const run = () => {
  if (!keepsDrawing([...kept.values()].map(({ slot }) => slot))) {
    frame = 0
    return
  }
  frames += 1
  for (const entry of kept.values()) draw(entry)
  frame = requestAnimationFrame(run)
}

const saveAll = () => {
  for (const entry of kept.values()) {
    entry.following.flush()
    entry.naming.flush()
    if (entry.attached) webSave(entry.shown.getWebContentsId(), entry.key)
  }
}

addEventListener("pagehide", saveAll)

export const keptPage = (key: string, url: string, at: string | null): Kept => {
  const have = kept.get(key)
  if (have) return have
  const restoring = webHasHistory(key)
  const last = at !== null && opensOutside(at) ? at : url
  const shown = webview(restoring ? restoringSrc(key) : last)
  const following = follower(
    last,
    () => shown.getURL(),
    (address) => entry.tell?.(address),
  )
  const naming = namer(
    () => shown.getURL(),
    (title) => entry.named?.(title),
  )
  const entry: Kept = {
    key,
    shown,
    restoring,
    slot: null,
    attached: false,
    applied: url,
    styled: "",
    clippers: null,
    tell: null,
    following,
    named: null,
    naming,
  }
  const keep = () => webKeep(shown.getWebContentsId(), key)
  shown.addEventListener("did-attach", () => {
    entry.attached = true
  })
  const ready = () => {
    shown.removeEventListener("dom-ready", ready)
    keep()
  }
  shown.addEventListener("dom-ready", ready)
  shown.addEventListener("dom-ready", () => applyZoom(shown))
  shown.addEventListener("did-navigate", () => {
    applyZoom(shown)
    following.moved()
    naming.left()
  })
  shown.addEventListener("page-title-updated", ({ title, explicitSet }) => naming.titled(title, explicitSet))
  shown.addEventListener("did-finish-load", naming.loaded)
  shown.addEventListener("did-navigate-in-page", ({ isMainFrame }) => {
    if (isMainFrame) following.moved()
  })
  hide(entry)
  layerOf().append(shown)
  kept.set(key, entry)
  return entry
}

export const placeKept = (entry: Kept, slot: HTMLElement) => {
  entry.slot = slot
  entry.clippers = null
  if (frame === 0) frame = requestAnimationFrame(run)
}

export const unplaceKept = (entry: Kept, slot: HTMLElement) => {
  if (entry.slot !== slot) return
  entry.slot = null
  if (entry.attached) webSave(entry.shown.getWebContentsId(), entry.key)
  hide(entry)
}

export const letGoOfPagesOutside = (live: ReadonlySet<string>, remembered: readonly string[] = []) => {
  const gone = stale(kept.keys(), live)
  for (const key of gone) {
    kept.get(key)?.following.stop()
    kept.get(key)?.naming.stop()
    kept.get(key)?.shown.remove()
    kept.delete(key)
  }
  webLive([...live, ...remembered])
}

export const viewInside = (frame: Element): WebviewTag | undefined =>
  [...kept.values()].find((entry) => entry.slot !== null && frame.contains(entry.slot))?.shown

export const panelOfPage = (target: EventTarget | null): string | null => {
  const entry = [...kept.values()].find(({ shown }) => shown === target)
  return entry?.slot?.closest("[data-panel]")?.getAttribute("data-panel") ?? null
}
