import { focusFront } from "./focus.ts"

export const LAYERS = ["popover", "menu", "modal", "alert", "toast", "tooltip"] as const

export type Layer = (typeof LAYERS)[number]

type Placement = { readonly layer: Layer; readonly lift: number }

type Away = "press" | "press-wheel" | "none"

type Spec = {
  readonly layer: Layer
  readonly element: HTMLElement
  readonly opener: Element | null
  readonly dismiss: () => void
  readonly escape?: () => void
  readonly escapes?: boolean
  readonly dismissable?: boolean
  readonly away?: Away
  readonly keeps?: string
  readonly blocking?: boolean
}

type Entry = Placement & {
  readonly seq: number
  readonly element: HTMLElement
  readonly dismiss: () => void
  readonly escape: () => void
  readonly escapes: boolean
  readonly dismissable: boolean
  readonly away: Away
  readonly keeps: string | null
  readonly blocking: boolean
}

const BLOCKING: readonly Layer[] = ["modal", "alert"]

const rank = (layer: Layer) => LAYERS.indexOf(layer)

export const placed = (layer: Layer, parent: Placement | null, open: readonly Placement[]): Placement => {
  const effective = parent !== null && rank(parent.layer) > rank(layer) ? parent.layer : layer
  const lifts = open.filter((each) => each.layer === effective).map((each) => each.lift)
  return { layer: effective, lift: lifts.length === 0 ? 0 : Math.max(...lifts) + 1 }
}

const above = (left: Entry, right: Entry) =>
  rank(left.layer) - rank(right.layer) || left.lift - right.lift || left.seq - right.seq

const entries: Entry[] = []
const inerted = new Set<Element>()
let sequence = 0

const ordered = () => [...entries].sort(above)

const holds = (entry: Entry, target: Element) => entry.element.contains(target) && !target.matches("[data-scrim]")

const topOf = (matching: (entry: Entry) => boolean) => ordered().findLast(matching)

export const closeTopOverlay = () => {
  const top = topOf((entry) => entry.dismissable)
  top?.dismiss()
  return top !== undefined
}

const keydown = (event: KeyboardEvent) => {
  if (event.key !== "Escape") return
  if (event.target instanceof Element && event.target.closest("[data-takes-escape]")) return
  const top = topOf((entry) => entry.dismissable)
  if (!top?.escapes) return
  event.preventDefault()
  event.stopImmediatePropagation()
  top.escape()
}

const awayFrom = (kind: "press" | "wheel") => (event: Event) => {
  const { target } = event
  if (!(target instanceof Element)) return
  const stack = ordered()
  const dismissing = stack.filter((entry, at) => {
    const wants = entry.away === "press-wheel" || (entry.away === "press" && kind === "press")
    const inside =
      stack.slice(at).some((each) => holds(each, target)) ||
      (entry.keeps !== null && target.closest(entry.keeps) !== null)
    return wants && !inside
  })
  for (const entry of dismissing.reverse()) entry.dismiss()
}

addEventListener("keydown", keydown, true)
addEventListener("pointerdown", awayFrom("press"), true)
addEventListener("wheel", awayFrom("wheel"), { capture: true, passive: true })

const syncInert = () => {
  const stack = ordered()
  const blocking = stack.findLast((entry) => entry.blocking && BLOCKING.includes(entry.layer))
  const want = new Set<Element>()
  if (blocking) {
    for (const entry of stack) if (above(entry, blocking) < 0) want.add(entry.element)
    for (const child of document.body.children) {
      if (!stack.some((entry) => child.contains(entry.element))) want.add(child)
    }
  }
  for (const each of inerted) {
    if (want.has(each)) continue
    each.removeAttribute("inert")
    inerted.delete(each)
  }
  for (const each of want) {
    if (each.hasAttribute("inert")) continue
    each.setAttribute("inert", "")
    inerted.add(each)
  }
}

const returnFocus = (opener: Element | null) =>
  queueMicrotask(() => {
    const now = document.activeElement
    if (now !== null && now !== document.body) return
    if (opener instanceof HTMLElement && opener.isConnected && opener !== document.body)
      opener.focus({ preventScroll: true })
    else focusFront()
  })

export const registerOverlay = (spec: Spec) => {
  const { element, opener, dismiss } = spec
  const parent = ordered().findLast((entry) => opener !== null && entry.element.contains(opener)) ?? null
  const here = placed(spec.layer, parent, entries)
  element.dataset.layer = here.layer
  element.style.setProperty("--lift", String(here.lift))
  const entry: Entry = {
    ...here,
    seq: sequence++,
    element,
    dismiss,
    escape: spec.escape ?? dismiss,
    escapes: spec.escapes ?? true,
    dismissable: spec.dismissable ?? true,
    away: spec.away ?? "press-wheel",
    keeps: spec.keeps ?? null,
    blocking: spec.blocking ?? true,
  }
  entries.push(entry)
  syncInert()
  return () => {
    entries.splice(entries.indexOf(entry), 1)
    syncInert()
    returnFocus(opener)
  }
}

export const overlayHost = () => {
  const found = document.getElementById("overlay-root")
  if (found) return found
  const host = document.createElement("div")
  host.id = "overlay-root"
  document.body.append(host)
  return host
}
