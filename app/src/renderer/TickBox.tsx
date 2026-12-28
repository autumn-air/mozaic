import type { Ticking } from "./useTicking.ts"

type Props = { ticking: Ticking; name: string; label: string }

export function TickBox({ ticking, name, label }: Props) {
  return (
    <input
      type="checkbox"
      className="kit-tick"
      aria-label={`Select ${label}`}
      checked={ticking.has(name)}
      onChange={() => {}}
      onClick={(event) => ticking.toggle(name, event.shiftKey)}
    />
  )
}
