import type { Filter } from "../generated/mozaic_ui.ts"
import type { Counted, Narrowing } from "./filtering.ts"

type Props = {
  filter: Filter
  chips: readonly Counted[]
  narrowing: Narrowing
  onNarrow: (narrowing: Narrowing) => void
}

export function FilterBar({ filter, chips, narrowing, onNarrow }: Props) {
  return (
    <div className="kit-filter">
      <input
        type="search"
        className="kit-search"
        placeholder={filter.placeholder}
        aria-label={filter.placeholder}
        value={narrowing.text}
        onChange={(event) => onNarrow({ ...narrowing, text: event.target.value })}
        onKeyDown={(event) => {
          if (event.key !== "Escape" || narrowing.text === "") return
          event.stopPropagation()
          onNarrow({ ...narrowing, text: "" })
        }}
      />
      <fieldset className="filter-chips" aria-label="Show">
        {chips.map(({ label, tag, count, tone }) => (
          <button
            key={label}
            type="button"
            className={tone !== null && count > 0 ? `filter-chip ${tone}` : "filter-chip"}
            aria-pressed={narrowing.tag === tag}
            onClick={() => onNarrow({ ...narrowing, tag })}
          >
            {label} <b>{count}</b>
          </button>
        ))}
      </fieldset>
    </div>
  )
}
