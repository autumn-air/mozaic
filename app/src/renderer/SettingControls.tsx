import { useAtomValue } from "@effect/atom-react"
import { Cause, Schema } from "effect"
import { AsyncResult } from "effect/reactivity"
import { type ReactNode, useEffect, useRef, useState } from "react"
import {
  ChoiceOption,
  Content,
  type SettingChoices,
  type SettingEditor,
  type SettingRange,
  type Theme,
} from "../generated/mozaic_ui.ts"
import { answerOf } from "./atoms.ts"
import { chooseFile } from "./bridge.ts"
import { segmented } from "./buttons.ts"
import type { Connection } from "./connection.ts"
import { Dropdown, type DropdownChoice } from "./Dropdown.tsx"
import { useHeld } from "./held.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { CANVAS } from "./kinds.ts"
import { Button } from "./kit/Button.tsx"
import { Chip } from "./kit/Chip.tsx"
import { Combobox } from "./kit/Combobox.tsx"
import { useDraft } from "./kit/draft.ts"
import { Field, Input } from "./kit/Field.tsx"
import { Skeleton } from "./kit/Skeleton.tsx"
import { Stepper } from "./kit/Stepper.tsx"
import { tip } from "./kit/tip.ts"
import { NameValueTable } from "./NameValueTable.tsx"
import { PathField } from "./PathField.tsx"
import { Problem } from "./Problem.tsx"
import { failure } from "./requests.ts"
import { SegmentedChoice } from "./SegmentedChoice.tsx"
import { ColorChoice, FontChoice, ShortcutChoice } from "./SettingPickers.tsx"
import { isDuration, type SettingRow, type Shape, shownText, spoken, typed, unset } from "./settingRows.ts"
import {
  boundsFor,
  choicesFor,
  type Line,
  offeredChoices,
  rangeFor,
  suffixOf,
  themeChoicesFor,
} from "./settingsPage.ts"

export type Save = (row: SettingRow, value: unknown) => void

const PICKERS = { font: FontChoice, color: ColorChoice, shortcut: ShortcutChoice } as const

const PATHS = new Set(["file-path", "folder-path"])

const decodeChoices = Schema.decodeUnknownSync(Schema.Array(ChoiceOption))

const decodeBlocks = Schema.decodeUnknownSync(Content)

const inner = (shape: Shape) => (shape.kind === "optional" ? shape.of : shape)

export type DrawnProps = { connection: Connection; pkg: string; editor: SettingEditor; payload: string; asOf: string }

export function DrawnSettings({ connection, pkg, editor, payload, asOf }: DrawnProps) {
  const result = useAtomValue(answerOf(pkg, `${pkg}/${editor.request}`, payload, asOf))
  const reply = useHeld(result)
  return (
    <>
      {AsyncResult.isFailure(result) && <Problem text={Cause.pretty(result.cause)} />}
      {reply !== undefined && (
        <KitBlocks
          connection={connection}
          stream={pkg}
          pkg={pkg}
          blocks={decodeBlocks(reply)}
          className="settings-drawn"
        />
      )}
    </>
  )
}

type AskedProps = { asked: SettingChoices; row: SettingRow; onSave: Save }

export function SettingChoicesControl({ asked, row, onSave }: AskedProps) {
  return asked.request ? (
    <AskedChoices asked={asked} request={asked.request} row={row} onSave={onSave} />
  ) : (
    <Offered asked={asked} choices={offeredChoices(asked)} row={row} onSave={onSave} />
  )
}

function AskedChoices({ asked, request, row, onSave }: AskedProps & { request: string }) {
  const result = useAtomValue(answerOf(row.pkg, `${row.pkg}/${request}`, "{}"))
  if (AsyncResult.isFailure(result)) return <Problem text={Cause.pretty(result.cause)} inline />
  if (!AsyncResult.isSuccess(result)) return <Skeleton label="Loading its choices…" inline />
  return (
    <Offered asked={asked} choices={offeredChoices(asked, decodeChoices(result.value))} row={row} onSave={onSave} />
  )
}

function Offered({ asked, choices, row, onSave }: AskedProps & { choices: readonly DropdownChoice[] }) {
  if (asked.open === true) {
    return (
      <Combobox
        label={row.label}
        value={String(row.value ?? "")}
        choices={choices}
        onChange={(value) => onSave(row, value)}
      />
    )
  }
  if (choices.length === 0 && (unset(row.value) || row.value === "")) {
    return <span className="hint">{asked.empty ?? "None yet"}</span>
  }
  if (row.shape.kind === "list") return <ManyOf row={row} choices={choices} onSave={onSave} />
  return <OneOf row={row} choices={choices} onSave={onSave} />
}

type OneOfProps = { row: SettingRow; choices: readonly DropdownChoice[]; onSave: Save }

export function OneOf({ row, choices, onSave }: OneOfProps) {
  const current = String(row.value ?? "")
  if (segmented(choices.length, undefined))
    return (
      <SegmentedChoice label={row.label} options={choices} current={current} onChoose={(value) => onSave(row, value)} />
    )
  return (
    <Dropdown
      label={row.label}
      current={current}
      choices={choices}
      emphasis="secondary"
      onChoose={(value) => onSave(row, value)}
    >
      {choices.find(({ value }) => value === current)?.name ?? current}
    </Dropdown>
  )
}

type LineProps = {
  row: SettingRow
  control?: ReactNode
  also?: readonly SettingRow[]
  nested?: boolean
  onSave: Save
}

export function SettingLine({ row, control, also = [], nested = false, onSave }: LineProps) {
  const changed = [row, ...also].filter((each) => each.changed)
  return (
    <Field
      label={
        <>
          {changed.length > 0 && <span className="dot warn" {...tip("Changed from the default")} aria-hidden="true" />}
          {row.label}
        </>
      }
      hint={row.doc}
      layout={row.unit === "name-value" ? "stacked" : "row"}
      group={also.length > 0}
      className={nested ? "setting nested" : "setting"}
    >
      {control ?? <Control row={row} onSave={onSave} />}
      {changed.length > 0 && (
        <Button
          emphasis="quiet"
          size="small"
          className="setting-reset"
          aria-label={`Reset ${row.label} to its default`}
          onClick={() => {
            for (const each of changed) onSave(each, null)
          }}
        >
          Reset
        </Button>
      )}
    </Field>
  )
}

export type Said = { readonly choices: readonly SettingChoices[]; readonly ranges: readonly SettingRange[] }

type RowControlProps = {
  row: SettingRow
  said: Said
  themes: readonly Theme[]
  onSave: Save
}

export function RowControl({ row, said, themes, onSave }: RowControlProps) {
  const asked = choicesFor(said.choices, row.key)
  if (row.unit === "name-value" && row.shape.kind === "list") {
    return (
      <NameValueTable
        label={row.label}
        lines={listed(row)}
        choices={asked ? offeredChoices(asked) : []}
        onSave={(lines) => onSave(row, lines)}
      />
    )
  }
  const typedPast = asked?.open === true && row.shape.kind === "list"
  if (asked && !typedPast) return <SettingChoicesControl asked={asked} row={row} onSave={onSave} />
  const themed = row.pkg === CANVAS ? themeChoicesFor(themes, row.key) : undefined
  if (themed) return <OneOf row={row} choices={themed} onSave={onSave} />
  return <Control row={row} range={rangeFor(said.ranges, row.key)} onSave={onSave} />
}

type ArrangedProps = {
  line: Line
  said: Said
  themes: readonly Theme[]
  onSave: Save
}

export function ArrangedLine({ line, said, themes, onSave }: ArrangedProps) {
  const { lead, rest, captions, when, under } = line
  const showing = when === null || String(lead.value) === when
  const control = (row: SettingRow) => <RowControl row={row} said={said} themes={themes} onSave={onSave} />
  const caption = (text: string | undefined) => text && <span className="setting-caption">{text}</span>
  if (under) {
    return (
      <>
        <SettingLine row={lead} control={control(lead)} onSave={onSave} />
        {showing &&
          rest.map((row) => (
            <SettingLine key={row.key.join(".")} row={row} control={control(row)} nested onSave={onSave} />
          ))}
      </>
    )
  }
  const shown = showing ? rest : []
  return (
    <SettingLine
      row={lead}
      also={shown}
      control={
        <>
          <span className="setting-part">
            {caption(captions[0])}
            {control(lead)}
          </span>
          {shown.map((row, index) => (
            <span key={row.key.join(".")} className="setting-part">
              {caption(captions[index + 1])}
              {control(row)}
            </span>
          ))}
        </>
      }
      onSave={onSave}
    />
  )
}

type ControlProps = { row: SettingRow; range?: SettingRange; onSave: Save }

const pickerFor = (row: SettingRow) =>
  inner(row.shape).kind === "text" && row.unit !== null && row.unit in PICKERS
    ? PICKERS[row.unit as keyof typeof PICKERS]
    : undefined

export function Control({ row, range, onSave }: ControlProps) {
  const { shape } = row
  const kind = inner(shape).kind
  const Picker = pickerFor(row)
  if (shape.kind === "switch") {
    const on = row.value === true
    return (
      <button
        type="button"
        role="switch"
        aria-checked={on}
        aria-label={row.label}
        className="toggle"
        onClick={() => onSave(row, !on)}
      >
        <span className="knob" aria-hidden="true" />
      </button>
    )
  }
  if (shape.kind === "choice") {
    const choices = shape.options.map(({ value, name }) => ({
      value,
      name: spoken(name),
      description: null,
      group: null,
    }))
    return <OneOf row={row} choices={choices} onSave={onSave} />
  }
  if (shape.kind === "number" && shape.whole && !shape.wide && !isDuration(row.unit)) {
    return <SettingStepper row={row} range={range} onSave={onSave} />
  }
  if (kind === "text" && row.unit !== null && PATHS.has(row.unit)) {
    return (
      <PathField
        label={row.label}
        value={shownText(row.value, row.unit)}
        unit={row.unit === "file-path" ? "file-path" : "folder-path"}
        onChange={(path) => onSave(row, typed(row.shape, path, row.unit))}
      />
    )
  }
  if (Picker) return <Picker row={row} onSave={onSave} />
  if (kind === "text" || kind === "number") return <Typed row={row} onSave={onSave} />
  if (shape.kind === "list" && shape.of.kind === "choice") {
    const choices = shape.of.options.map(({ value, name }) => ({
      value,
      name: spoken(name),
      description: null,
      group: null,
    }))
    return <ManyOf row={row} choices={choices} onSave={onSave} />
  }
  if (shape.kind === "list" && shape.of.kind === "text" && row.unit === "folder-path") {
    return <FolderList row={row} onSave={onSave} />
  }
  if (shape.kind === "list" && shape.of.kind === "text") return <ListEditor row={row} onSave={onSave} />
  return unset(row.value) ? (
    <span className="hint">None set</span>
  ) : (
    <code className="setting-raw" {...tip("Edit this one in settings.toml")}>
      {JSON.stringify(row.value)}
    </code>
  )
}

function SettingStepper({ row, range, onSave }: ControlProps) {
  const value = typeof row.value === "number" ? row.value : 0
  return (
    <Stepper
      label={row.label}
      value={value}
      bounds={boundsFor(row.shape, row.unit, range)}
      suffix={suffixOf(row.unit, value)}
      onChange={(next) => onSave(row, next)}
    />
  )
}

function Typed({ row, onSave }: { row: SettingRow; onSave: Save }) {
  const shown = shownText(row.value, row.unit)
  const { text, edit, settle } = useDraft(shown)
  const [problem, setProblem] = useState<string>()
  const suffix = suffixOf(row.unit, Number(row.value))

  const commit = (next: string) => {
    settle(next)
    if (next === shown) return
    try {
      onSave(row, typed(row.shape, next, row.unit))
      setProblem(undefined)
    } catch (error) {
      setProblem(failure(error))
    }
  }

  return (
    <>
      {problem && <Problem text={problem} inline />}
      <span className="setting-typed">
        <Input
          size={isDuration(row.unit) || suffix ? "short" : "regular"}
          code
          aria-label={row.label}
          value={text}
          placeholder={isDuration(row.unit) ? "10s, 2m, 1h 30m" : undefined}
          onChange={(event) => edit(event.currentTarget.value)}
          onBlur={() => commit(text)}
          onKeyDown={(event) => {
            if (event.key === "Enter") commit(text)
          }}
        />
        {suffix && <span className="setting-suffix">{suffix}</span>}
      </span>
    </>
  )
}

type ManyProps = { row: SettingRow; choices: readonly DropdownChoice[]; onSave: Save }

function ManyOf({ row, choices, onSave }: ManyProps) {
  const picked = listed(row)
  const known = new Set(choices.map(({ value }) => value))
  const all = [
    ...choices,
    ...picked.filter((id) => !known.has(id)).map((id) => ({ value: id, name: id, description: null, group: null })),
  ]
  const names = picked.map((id) => all.find(({ value }) => value === id)?.name ?? id)
  const toggle = (value: string) =>
    onSave(row, picked.includes(value) ? picked.filter((id) => id !== value) : [...picked, value])
  return (
    <Dropdown
      label={row.label}
      current={picked}
      choices={all}
      emphasis="secondary"
      className="setting-many"
      onChoose={toggle}
    >
      <span className="setting-many-names">{names.length === 0 ? "None" : names.join(", ")}</span>
    </Dropdown>
  )
}

const listed = (row: SettingRow) => (Array.isArray(row.value) ? row.value.map(String) : [])

function ListItems({ row, onSave }: { row: SettingRow; onSave: Save }) {
  const items = listed(row)
  return items.map((item) => (
    <Chip
      key={item}
      label={<code>{item}</code>}
      removeLabel={`Remove ${item} from ${row.label}`}
      onRemove={() =>
        onSave(
          row,
          items.filter((each) => each !== item),
        )
      }
    />
  ))
}

function ListEditor({ row, onSave }: { row: SettingRow; onSave: Save }) {
  const items = listed(row)
  const [adding, setAdding] = useState<string | null>(null)
  const field = useRef<HTMLInputElement>(null)

  useEffect(() => {
    if (adding === "") field.current?.focus()
  }, [adding])

  const add = (text: string) => {
    const item = text.trim()
    if (item !== "" && !items.includes(item)) onSave(row, [...items, item])
  }

  return (
    <span className="setting-list">
      <ListItems row={row} onSave={onSave} />
      {adding === null ? (
        <Chip label="+ Add" className="setting-add" openLabel={`Add to ${row.label}`} onClick={() => setAdding("")} />
      ) : (
        <Input
          ref={field}
          size="short"
          code
          aria-label={`Add to ${row.label}`}
          placeholder="Add…"
          value={adding}
          onChange={(event) => setAdding(event.currentTarget.value)}
          onBlur={() => {
            add(adding)
            setAdding(null)
          }}
          onKeyDown={(event) => {
            if (event.key !== "Enter") return
            add(adding)
            setAdding("")
          }}
        />
      )}
    </span>
  )
}

function FolderList({ row, onSave }: { row: SettingRow; onSave: Save }) {
  const folders = listed(row)
  const add = () =>
    chooseFile("folder").then((folder) => {
      if (folder !== null && !folders.includes(folder)) onSave(row, [...folders, folder])
    })
  return (
    <span className="setting-list">
      <ListItems row={row} onSave={onSave} />
      <Chip label="+ Add a folder…" className="setting-add" openLabel={`Add a folder to ${row.label}`} onClick={add} />
    </span>
  )
}
