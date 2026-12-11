import { useState } from "react"
import type { DropdownChoice } from "./Dropdown.tsx"
import { Chip } from "./kit/Chip.tsx"
import { Combobox } from "./kit/Combobox.tsx"
import { useDraft } from "./kit/draft.ts"
import { Input } from "./kit/Field.tsx"
import { keyedPairs, type Pair, withoutPair, withPair } from "./nameValue.ts"

type Props = {
  label: string
  lines: readonly string[]
  choices: readonly DropdownChoice[]
  onSave: (lines: readonly string[]) => void
}

export function NameValueTable({ label, lines, choices, onSave }: Props) {
  const [adding, setAdding] = useState<Pair | null>(null)

  const added = (pair: Pair) => {
    if (pair.name.trim() === "" || pair.value.trim() === "") return setAdding(pair)
    setAdding(null)
    onSave(withPair(lines, lines.length, pair))
  }

  return (
    <div className="setting-pairs">
      {keyedPairs(lines).map(({ key, pair }, at) => (
        <PairRow
          key={key}
          where={`row ${at + 1} of ${label}`}
          pair={pair}
          choices={choices}
          onChange={(next) => onSave(withPair(lines, at, next))}
          onRemove={() => onSave(withoutPair(lines, at))}
        />
      ))}
      {adding && (
        <PairRow
          where={`the new row of ${label}`}
          pair={adding}
          choices={choices}
          onChange={added}
          onRemove={() => setAdding(null)}
        />
      )}
      {!adding && (
        <Chip
          label="+ Add a row"
          className="setting-add"
          openLabel={`Add a row to ${label}`}
          onClick={() => setAdding({ name: "", value: "" })}
        />
      )}
    </div>
  )
}

type RowProps = {
  where: string
  pair: Pair
  choices: readonly DropdownChoice[]
  onChange: (pair: Pair) => void
  onRemove: () => void
}

function PairRow({ where, pair, choices, onChange, onRemove }: RowProps) {
  const { text, edit, settle } = useDraft(pair.value)
  const commit = () => {
    settle(text)
    if (text !== pair.value) onChange({ ...pair, value: text })
  }
  return (
    <>
      <Combobox
        label={`Name, ${where}`}
        value={pair.name}
        choices={choices}
        size="fill"
        code
        onChange={(name) => onChange({ ...pair, name })}
      />
      <Input
        size="fill"
        code
        aria-label={`Value, ${where}`}
        value={text}
        onChange={(event) => edit(event.currentTarget.value)}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter") commit()
        }}
      />
      <button type="button" className="setting-pair-remove" aria-label={`Remove ${where}`} onClick={onRemove}>
        ×
      </button>
    </>
  )
}
