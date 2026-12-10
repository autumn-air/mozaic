import { type RefObject, useEffect, useEffectEvent } from "react"
import { focusFront } from "./focus.ts"

const ITEMS = '[role="menuitem"], [role="menuitemradio"], [role="menuitemcheckbox"]'

const STEPS: Readonly<Record<string, (at: number, count: number) => number>> = {
  ArrowDown: (at) => at + 1,
  ArrowUp: (at) => at - 1,
  Home: () => 0,
  End: (_, count) => count - 1,
}

export const steppedItem = (key: string, at: number, count: number) => {
  const step = STEPS[key]
  if (!step || count === 0) return null
  if (at < 0 && key === "ArrowUp") return count - 1
  return (step(at, count) + count) % count
}

const typing = (event: KeyboardEvent) =>
  event.target instanceof HTMLInputElement && (event.key === "Home" || event.key === "End")

type Options = { readonly focused?: boolean; readonly onBack?: () => void }

export const useMenuKeys = (menu: RefObject<HTMLElement | null>, onClose: () => void, options: Options = {}) => {
  const close = useEffectEvent(onClose)
  const back = useEffectEvent(() => options.onBack?.())
  const focused = options.focused ?? true
  const backs = options.onBack !== undefined
  useEffect(() => {
    const held = menu.current
    if (!held) return
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null
    const items = () => [...held.querySelectorAll<HTMLElement>(ITEMS)]
    if (focused)
      (held.querySelector<HTMLElement>('[aria-checked="true"]') ?? items()[0])?.focus({ preventScroll: true })
    const keyed = (event: KeyboardEvent) => {
      if (event.key === "Escape" || (backs && event.key === "ArrowLeft")) {
        event.preventDefault()
        event.stopPropagation()
        if (event.key === "Escape") close()
        else back()
        return
      }
      if (typing(event)) return
      const all = items()
      const at = document.activeElement instanceof HTMLElement ? all.indexOf(document.activeElement) : -1
      const next = steppedItem(event.key, at, all.length)
      if (next === null) return
      event.preventDefault()
      all[next]?.focus()
    }
    held.addEventListener("keydown", keyed)
    return () => {
      held.removeEventListener("keydown", keyed)
      const now = document.activeElement
      if (now !== null && now !== document.body && !held.contains(now)) return
      if (opener?.isConnected && opener !== document.body) opener.focus({ preventScroll: true })
      else focusFront()
    }
  }, [menu, focused, backs])
}
