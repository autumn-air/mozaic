import { type KeyboardEvent, useId, useRef, useState } from "react"
import { usePlaced } from "../fitted.ts"
import { Overlay } from "../Overlay.tsx"
import { grouped } from "../options.ts"
import { type ComboChoice, comboOptions, movedActive } from "./combo.ts"
import { useDraft } from "./draft.ts"
import { Input, type InputSize } from "./Field.tsx"

type Props = {
  label: string
  value: string
  choices: readonly ComboChoice[]
  size?: InputSize
  code?: boolean
  onChange: (value: string) => void
}

type Row = { readonly choice: ComboChoice; readonly typed: boolean }

const asTyped = (text: string): ComboChoice => ({
  value: text,
  name: `Use “${text}” as typed`,
  description: null,
  group: null,
})

export function Combobox({ label, value, choices, size, code, onChange }: Props) {
  const id = useId()
  const field = useRef<HTMLInputElement>(null)
  const { text, edit, settle } = useDraft(value)
  const [open, setOpen] = useState(false)
  const [active, setActive] = useState<number | null>(null)
  const { listed, typed } = comboOptions(choices, text, value)
  const rows: readonly Row[] = [
    ...listed.map((choice) => ({ choice, typed: false })),
    ...(typed === null ? [] : [{ choice: asTyped(typed), typed: true }]),
  ]
  const optionId = (at: number) => `${id}-option-${at}`

  const close = () => {
    setOpen(false)
    setActive(null)
  }

  const commit = (next: string) => {
    close()
    settle(next)
    if (next !== value) onChange(next)
  }

  const keyed = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault()
      setOpen(true)
      setActive(movedActive(active, rows.length, event.key === "ArrowDown" ? 1 : -1))
    }
    if (event.key !== "Enter") return
    event.preventDefault()
    const picked = open && active !== null ? rows[active] : undefined
    commit(picked ? picked.choice.value : text.trim())
  }

  return (
    <span className="kit-combo" data-combo={id}>
      <Input
        ref={field}
        role="combobox"
        size={size}
        code={code}
        aria-label={label}
        aria-expanded={open}
        aria-controls={open ? `${id}-list` : undefined}
        aria-autocomplete="list"
        aria-activedescendant={open && active !== null ? optionId(active) : undefined}
        value={text}
        onChange={(event) => {
          edit(event.currentTarget.value)
          setOpen(true)
          setActive(null)
        }}
        onClick={() => setOpen(true)}
        onBlur={() => (text === value ? close() : commit(text.trim()))}
        onKeyDown={keyed}
      />
      <span className="kit-combo-chevron" aria-hidden="true">
        ▾
      </span>
      {open && rows.length > 0 && field.current && (
        <ComboList
          id={`${id}-list`}
          label={label}
          anchor={field.current.getBoundingClientRect()}
          keeps={`[data-combo="${CSS.escape(id)}"]`}
          rows={rows}
          saved={value}
          active={active}
          optionId={optionId}
          onPick={commit}
          onClose={close}
        />
      )}
    </span>
  )
}

type ListProps = {
  id: string
  label: string
  anchor: DOMRect
  keeps: string
  rows: readonly Row[]
  saved: string
  active: number | null
  optionId: (at: number) => string
  onPick: (value: string) => void
  onClose: () => void
}

function ComboList({ id, label, anchor, keeps, rows, saved, active, optionId, onPick, onClose }: ListProps) {
  const box = useRef<HTMLDivElement>(null)
  const style = usePlaced(box, { below: { left: anchor.left, top: anchor.top, bottom: anchor.bottom } })
  const listed = rows.filter((row) => !row.typed)
  const typed = rows.find((row) => row.typed)
  const option = (row: Row, at: number) => (
    <div
      key={`${row.typed}-${row.choice.value}`}
      id={optionId(at)}
      role="option"
      aria-selected={active === at}
      className={active === at ? "kit-menu-item active" : "kit-menu-item"}
      tabIndex={-1}
      onMouseDown={(event) => {
        event.preventDefault()
        onPick(row.choice.value)
      }}
    >
      <span className="kit-menu-icon" aria-hidden="true">
        {!row.typed && row.choice.value === saved ? "✓" : null}
      </span>
      <span className="kit-menu-text">
        <span className="kit-menu-name">{row.choice.name}</span>
        {row.choice.description && <small className="kit-menu-detail">{row.choice.description}</small>}
      </span>
    </div>
  )
  return (
    <Overlay layer="menu" onDismiss={onClose} keeps={keeps} blocking={false}>
      <div ref={box} id={id} className="kit-menu kit-combo-list" role="listbox" aria-label={label} style={style}>
        {grouped(listed.map((row) => row.choice)).map((run) => {
          const drawn = run.choices.map((choice) => {
            const at = rows.findIndex((row) => !row.typed && row.choice === choice)
            return option(rows[at] as Row, at)
          })
          return run.group === null ? (
            drawn
          ) : (
            <fieldset key={run.group} className="kit-menu-run">
              <legend className="kit-menu-group">{run.group}</legend>
              {drawn}
            </fieldset>
          )
        })}
        {typed && listed.length > 0 && <hr className="kit-menu-separator" />}
        {typed && option(typed, rows.length - 1)}
      </div>
    </Overlay>
  )
}
