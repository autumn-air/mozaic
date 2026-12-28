import { useState } from "react"
import type { ListField as Listing } from "../generated/mozaic_ui.ts"
import { Chip } from "./kit/Chip.tsx"
import { added, keyedWords, listValues, removedAt } from "./listField.ts"

type Props = {
  id: string
  list: Listing
  value: string
  onChange: (value: string) => void
}

export function ListFieldView({ id, list, value, onChange }: Props) {
  const [typed, setTyped] = useState("")
  const words = listValues(value)
  const add = (text: string) => {
    setTyped("")
    onChange(added(value, text))
  }
  return (
    <div className="kit-list-field">
      {keyedWords(words).map(({ word, at, key }) => (
        <Chip key={key} label={word} onRemove={() => onChange(removedAt(value, at))} removeLabel={`Remove ${word}`} />
      ))}
      <input
        id={id}
        className="kit-list-input"
        value={typed}
        placeholder={list.placeholder ?? undefined}
        onChange={(event) =>
          event.target.value.includes(",") ? add(event.target.value) : setTyped(event.target.value)
        }
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.metaKey && !event.nativeEvent.isComposing) {
            event.preventDefault()
            add(typed)
          }
          if (event.key === "Backspace" && typed === "" && words.length > 0)
            onChange(removedAt(value, words.length - 1))
        }}
        onPaste={(event) => {
          const text = event.clipboardData.getData("text")
          if (!text.includes("\n")) return
          event.preventDefault()
          add(`${typed}${text}`)
        }}
        onBlur={() => add(typed)}
      />
    </div>
  )
}
