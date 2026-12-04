import { type RefObject, useEffect } from "react"

const FOCUSABLE = "textarea, input, select, button, [href], [contenteditable='true'], [tabindex]:not([tabindex='-1'])"

const TYPING = "textarea, input, [contenteditable='true']"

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
