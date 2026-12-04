import { type KeyboardEvent, useRef } from "react"
import type { Choice } from "../generated/mozaic_ui.ts"
import { type Chose, useChosen } from "./settled.ts"

const STEPS: Readonly<Record<string, number>> = { ArrowRight: 1, ArrowLeft: -1 }

export const tabId = (label: string, value: string) => `tab-${label}-${value}`.replaceAll(/\s+/g, "-")

export function TabsView({ tabs, onChoose }: { tabs: Choice; onChoose: Chose }) {
  const list = useRef<HTMLDivElement>(null)
  const [chosen, choose] = useChosen(tabs.chosen, onChoose)
  const { options } = tabs

  const move = (event: KeyboardEvent, at: number) => {
    const step = STEPS[event.key]
    if (step === undefined) return
    event.preventDefault()
    const to = (at + step + options.length) % options.length
    const next = options[to]
    if (!next) return
    choose(next.value)
    list.current?.querySelectorAll<HTMLElement>('[role="tab"]')[to]?.focus()
  }

  return (
    <div ref={list} className="kit-tabs" role="tablist" aria-label={tabs.label}>
      {options.map(({ value, label }, at) => {
        const selected = value === chosen
        return (
          <button
            key={value}
            id={tabId(tabs.label, value)}
            type="button"
            role="tab"
            aria-selected={selected}
            tabIndex={selected ? 0 : -1}
            onClick={() => choose(value)}
            onKeyDown={(event) => move(event, at)}
          >
            {label}
          </button>
        )
      })}
    </div>
  )
}
