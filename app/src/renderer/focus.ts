import { type RefObject, useEffect } from "react"

const FOCUSABLE = "textarea, input, select, button, [href], [contenteditable='true'], [tabindex]:not([tabindex='-1'])"

const TYPING = "textarea, input, [contenteditable='true']"

const FOCUS_KEY = "mozaic-reload-focus"

const FOCUS_WAIT_MS = 10_000

type Held = { readonly panel: string; readonly start: number | null; readonly end: number | null }

const heldFrom = (stored: string | null): Held | null => {
  try {
    const value: unknown = stored === null ? null : JSON.parse(stored)
    return typeof value === "object" && value !== null && "panel" in value && typeof value.panel === "string"
      ? (value as Held)
      : null
  } catch {
    return null
  }
}

const selectionOf = (element: Element) =>
  element instanceof HTMLTextAreaElement || element instanceof HTMLInputElement
    ? { start: element.selectionStart, end: element.selectionEnd }
    : { start: null, end: null }

export const rememberFocus = (store: Storage, active: Element | null) => {
  const panel = active?.closest("[data-panel]")?.getAttribute("data-panel")
  if (!active || !panel || !active.matches(TYPING)) return store.removeItem(FOCUS_KEY)
  store.setItem(FOCUS_KEY, JSON.stringify({ panel, ...selectionOf(active) }))
}

const typingIn = (panel: string) => {
  for (const frame of document.querySelectorAll(`[data-panel="${CSS.escape(panel)}"]`)) {
    const field = frame.querySelector<HTMLElement>(TYPING)
    if (field) return field
  }
  return null
}

const placeFocus = ({ panel, start, end }: Held) => {
  if (document.activeElement?.matches(TYPING)) return true
  const field = typingIn(panel)
  if (!field) return false
  field.focus({ preventScroll: true })
  if (start !== null && end !== null && "setSelectionRange" in field && typeof field.setSelectionRange === "function")
    field.setSelectionRange(start, end)
  return true
}

export const restoreFocus = (store: Storage) => {
  const stored = store.getItem(FOCUS_KEY)
  store.removeItem(FOCUS_KEY)
  const held = heldFrom(stored)
  if (!held || placeFocus(held)) return
  const watcher = new MutationObserver(() => {
    if (placeFocus(held)) watcher.disconnect()
  })
  watcher.observe(document.body, { childList: true, subtree: true })
  setTimeout(() => watcher.disconnect(), FOCUS_WAIT_MS)
}

export const keepFocusAcrossReload = () => {
  window.addEventListener("beforeunload", () => rememberFocus(sessionStorage, document.activeElement))
  restoreFocus(sessionStorage)
}

export const focusFront = () => {
  const front = document.querySelector("[data-panel].focused") ?? document.querySelector(".pane[data-panel]")
  const target = front?.querySelector<HTMLElement>(TYPING) ?? front?.querySelector<HTMLElement>(FOCUSABLE)
  target?.focus({ preventScroll: true })
}

export const useReturnsFocus = () => {
  useEffect(() => {
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null
    return () => {
      requestAnimationFrame(() => {
        const now = document.activeElement
        if (now !== null && now !== document.body) return
        if (opener?.isConnected && opener !== document.body) opener.focus({ preventScroll: true })
        else focusFront()
      })
    }
  }, [])
}

export const useTakesFocus = (box: RefObject<HTMLElement | null>) => {
  useEffect(() => {
    const held = box.current
    if (!held || held.contains(document.activeElement)) return
    const first =
      held.querySelector<HTMLElement>("[data-start], [aria-pressed='true']") ??
      held.querySelector<HTMLElement>(`:is(${FOCUSABLE}):not([data-done])`)
    if (first) return first.focus({ preventScroll: true })
    held.tabIndex = -1
    held.focus({ preventScroll: true })
  }, [box])
}

export const useInertBehind = (box: RefObject<HTMLElement | null>) => {
  useEffect(() => {
    const own = box.current?.closest("body > *")
    const behind = [...document.body.children].filter((each) => each !== own && !each.hasAttribute("inert"))
    for (const each of behind) each.setAttribute("inert", "")
    return () => {
      for (const each of behind) each.removeAttribute("inert")
    }
  }, [box])
}
