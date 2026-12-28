import { type ClipboardEvent, useId, useRef } from "react"
import type { PairField } from "../generated/mozaic_ui.ts"
import { Button } from "./kit/Button.tsx"
import { Input } from "./kit/Field.tsx"
import { tip } from "./kit/tip.ts"
import { envLines, keyedRows, type Named, pairRows, pasted, repeatedName, written } from "./pairsField.ts"

type Props = {
  label: string
  pairs: PairField
  value: string
  onChange: (value: string) => void
}

const EMPTY: Named = { name: "", value: "" }

export function PairsFieldView({ label, pairs, value, onChange }: Props) {
  const rows = pairRows(value)
  const shown = rows.length === 0 ? [EMPTY] : rows
  const repeated = repeatedName(value)
  const problem = useId()
  const adding = useRef(false)
  const set = (at: number, next: Named) => onChange(written(shown.map((row, index) => (index === at ? next : row))))
  const paste = (at: number, part: keyof Named) => (event: ClipboardEvent<HTMLInputElement>) => {
    const text = event.clipboardData.getData("text")
    const found = envLines(text)
    if (found.length === 0 || (part === "value" && !text.includes("\n"))) return
    event.preventDefault()
    onChange(pasted(written(shown), at, found))
  }
  return (
    <div className="kit-pairs">
      {keyedRows(shown).map(({ row, at, key }) => {
        const where = `${label}, row ${at + 1}`
        return (
          <div key={key} className="kit-pair">
            <Input
              size="fill"
              code
              aria-label={`Name in ${where}`}
              aria-invalid={repeated !== null && row.name.trim() === repeated ? true : undefined}
              aria-describedby={repeated === null ? undefined : problem}
              placeholder={pairs.namePlaceholder ?? undefined}
              value={row.name}
              ref={(node) => {
                if (node === null || !adding.current || at !== shown.length - 1) return
                adding.current = false
                node.focus()
              }}
              onChange={(event) => set(at, { ...row, name: event.target.value })}
              onPaste={paste(at, "name")}
            />
            <span aria-hidden="true" className="kit-pair-equals">
              =
            </span>
            <Input
              size="fill"
              code
              aria-label={`Value in ${where}`}
              placeholder={pairs.valuePlaceholder ?? undefined}
              value={row.value}
              onChange={(event) => set(at, { ...row, value: event.target.value })}
              onPaste={paste(at, "value")}
            />
            <button
              type="button"
              className="kit-pair-remove"
              aria-label={`Remove row ${at + 1} of ${label}`}
              {...tip("Remove")}
              onClick={() => onChange(written(shown.filter((_, index) => index !== at)))}
            >
              ×
            </button>
          </div>
        )
      })}
      {repeated !== null && (
        <span id={problem} className="kit-field-problem" role="alert">
          {repeated} is used twice
        </span>
      )}
      <Button
        emphasis="quiet"
        size="small"
        className="kit-pairs-add"
        onClick={() => {
          adding.current = true
          onChange(written([...shown, EMPTY]))
        }}
      >
        + Add a row
      </Button>
    </div>
  )
}
