import { type RefObject, useEffect, useEffectEvent } from "react"

export const useAway = (held: RefObject<HTMLElement | null>, onAway: () => void, alsoInside = ".floating-menu") => {
  const away = useEffectEvent((event: Event) => {
    const { target } = event
    const inside = target instanceof Element && (held.current?.contains(target) || target.closest(alsoInside) !== null)
    if (!inside) onAway()
  })
  useEffect(() => {
    addEventListener("pointerdown", away, true)
    addEventListener("wheel", away, true)
    return () => {
      removeEventListener("pointerdown", away, true)
      removeEventListener("wheel", away, true)
    }
  }, [])
}
