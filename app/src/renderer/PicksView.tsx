import type { PickList, Picks } from "../generated/mozaic_ui.ts"
import { toggledValues } from "./forms.ts"
import { useSettled } from "./settled.ts"

type PicksProps = {
  id: string
  picks: Picks
  chosen: readonly string[]
  onPick: (option: string) => void
  onPickAgain?: (option: string) => void
}

export function PicksView({ id, picks, chosen, onPick, onPickAgain }: PicksProps) {
  return (
    <div className="kit-picks">
      {picks.options.map((option) => (
        <label key={option.value} className="kit-pick">
          <input
            type={picks.many ? "checkbox" : "radio"}
            name={id}
            checked={chosen.includes(option.value)}
            onChange={() => onPick(option.value)}
            onClick={() => {
              if (!picks.many && chosen.includes(option.value)) onPickAgain?.(option.value)
            }}
            onKeyDown={(event) => {
              if (event.key !== " " || picks.many || !chosen.includes(option.value)) return
              event.preventDefault()
              onPickAgain?.(option.value)
            }}
          />
          <span className="kit-pick-text">
            <span>{option.label}</span>
            {option.description && <span className="hint">{option.description}</span>}
          </span>
        </label>
      ))}
    </div>
  )
}

type ListProps = {
  id: string
  list: PickList
  onSend: (values: readonly string[]) => Promise<boolean>
}

export function PickListView({ id, list, onSend }: ListProps) {
  const [chosen, setChosen] = useSettled(list.chosen)
  const pick = (option: string) => {
    const next = toggledValues(list.picks, chosen, option)
    setChosen(next)
    onSend(next).then((sent) => {
      if (!sent) setChosen(list.chosen)
    })
  }
  return (
    <fieldset className="kit-pick-list">
      {list.label && <legend>{list.label}</legend>}
      <PicksView id={id} picks={list.picks} chosen={chosen} onPick={pick} />
    </fieldset>
  )
}
