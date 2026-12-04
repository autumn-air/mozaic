import { useEffect, useReducer, useState } from "react"
import type { Quiet } from "../generated/mozaic_ui.ts"

const SEEN = new Map<string, number>()

const secondsOf = (quiet: Quiet | null | undefined) => (quiet?._tag === "afterSeconds" ? quiet.value : null)

export const isShown = (quiet: Quiet | null | undefined, seenAt: number, now: number) =>
  quiet == null ? true : quiet._tag === "menuOnly" ? false : now < seenAt + quiet.value * 1000

export const useShown = (key: string, quiet: Quiet | null | undefined): boolean => {
  const [, again] = useReducer((count: number) => count + 1, 0)
  const [seenAt] = useState(() => {
    const known = SEEN.get(key) ?? Date.now()
    SEEN.set(key, known)
    return known
  })
  const seconds = secondsOf(quiet)
  useEffect(() => {
    if (seconds === null) return
    const left = seenAt + seconds * 1000 - Date.now()
    if (left <= 0) return
    const timer = setTimeout(again, left)
    return () => clearTimeout(timer)
  }, [seconds, seenAt])
  useEffect(() => () => void SEEN.delete(key), [key])
  return isShown(quiet, seenAt, Date.now())
}
