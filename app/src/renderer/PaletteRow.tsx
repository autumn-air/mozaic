import type { Entry } from "./commands.ts"
import { tip } from "./kit/tip.ts"
import { Marked } from "./Marked.tsx"

type Props = {
  id: string
  entry: Entry
  selected: boolean
  onHover: () => void
  onRun: (alternate: boolean) => void
}

export function PaletteRow({ id, entry, selected, onHover, onRun }: Props) {
  return (
    <button
      id={id}
      type="button"
      tabIndex={-1}
      role="option"
      aria-selected={selected}
      className="palette-item"
      onMouseEnter={onHover}
      onClick={(event) => onRun(event.shiftKey)}
    >
      <span className="grow">
        <Marked text={entry.label} marks={entry.marks?.label} />
      </span>
      <span className="hint palette-detail" {...tip(entry.detail)}>
        <Marked text={entry.detail} marks={entry.marks?.detail} />
      </span>
      {entry.shortcut != null && <kbd className="kit-menu-shortcut">{entry.shortcut}</kbd>}
    </button>
  )
}
