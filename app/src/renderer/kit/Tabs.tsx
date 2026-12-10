import { type KeyboardEvent, type ReactNode, useRef } from "react"
import { tip } from "./tip.ts"

export type Tab = { readonly value: string; readonly label: ReactNode }

type Props = {
  label: string
  tabs: readonly Tab[]
  chosen: string | null
  onChoose: (value: string) => void
  vertical?: boolean
  idOf?: (value: string) => string
  className?: string
}

const STEPS: Readonly<Record<"row" | "column", Readonly<Record<string, number>>>> = {
  row: { ArrowRight: 1, ArrowLeft: -1 },
  column: { ArrowDown: 1, ArrowUp: -1 },
}

export const steppedTab = (key: string, at: number, count: number, vertical: boolean) => {
  if (key === "Home") return 0
  if (key === "End") return count - 1
  const step = STEPS[vertical ? "column" : "row"][key]
  return step === undefined ? null : (at + step + count) % count
}

export function Tabs({ label, tabs, chosen, onChoose, vertical = false, idOf, className }: Props) {
  const list = useRef<HTMLDivElement>(null)
  const chosenAt = tabs.findIndex(({ value }) => value === chosen)
  const focusable = chosenAt === -1 ? 0 : chosenAt

  const moved = (event: KeyboardEvent, at: number) => {
    const to = steppedTab(event.key, at, tabs.length, vertical)
    const next = to === null ? undefined : tabs[to]
    if (to === null || next === undefined) return
    event.preventDefault()
    onChoose(next.value)
    list.current?.querySelectorAll<HTMLElement>('[role="tab"]')[to]?.focus()
  }

  return (
    <div
      ref={list}
      className={["kit-tabs", vertical && "vertical", className].filter(Boolean).join(" ")}
      role="tablist"
      aria-label={label}
      aria-orientation={vertical ? "vertical" : undefined}
    >
      {tabs.map(({ value, label: shown }, at) => (
        <button
          key={value}
          id={idOf?.(value)}
          type="button"
          role="tab"
          aria-selected={at === chosenAt}
          tabIndex={at === focusable ? 0 : -1}
          {...tip(typeof shown === "string" ? shown : undefined)}
          onClick={() => onChoose(value)}
          onKeyDown={(event) => moved(event, at)}
        >
          {shown}
        </button>
      ))}
    </div>
  )
}
