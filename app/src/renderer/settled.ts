import { useState } from "react"

export type Chose = (value: string) => unknown

export const useSettled = <T>(value: T): readonly [T, (next: T) => void] => {
  const settled = JSON.stringify(value)
  const [state, setState] = useState({ settled, shown: value })
  const settle = (next: T) => setState({ settled, shown: next })
  if (state.settled === settled) return [state.shown, settle]
  setState({ settled, shown: value })
  return [value, settle]
}

export const useChosen = (chosen: string, onChoose: Chose) => {
  const [shown, setShown] = useSettled(chosen)
  const choose = (value: string) => {
    const sent = onChoose(value)
    if (!(sent instanceof Promise)) return
    setShown(value)
    sent.then((worked) => {
      if (worked === false) setShown(chosen)
    })
  }
  return [shown, choose] as const
}
