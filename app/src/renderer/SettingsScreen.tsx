import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { Cause, Effect, Schema } from "effect"
import { AsyncResult } from "effect/reactivity"
import { type ReactNode, useEffect, useState } from "react"
import {
  ChoiceOption,
  Content,
  type Rails as RailsArgs,
  type SettingChoices,
  type SettingEditor,
} from "../generated/mozaic_ui.ts"
import type { DescribedSettings } from "../generated/mozaic_window.ts"
import {
  answerOf,
  extensionSettingsAtom,
  pathWantedAtom,
  type SettingsPlace,
  settingAlsoTablesAtom,
  settingChoicesTablesAtom,
  settingEditorTablesAtom,
  settingsTabTablesAtom,
  themesAtom,
} from "./atoms.ts"
import { chooseFile } from "./bridge.ts"
import { segmented } from "./buttons.ts"
import type { Connection } from "./connection.ts"
import { DialogFrame } from "./DialogFrame.tsx"
import { Dropdown, type DropdownChoice } from "./Dropdown.tsx"
import { useHeld } from "./held.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { CANVAS } from "./kinds.ts"
import { PresetRow } from "./Presets.tsx"
import { Problem } from "./Problem.tsx"
import type { ArrangedRail } from "./Rail.tsx"
import { failure } from "./requests.ts"
import { SegmentedChoice } from "./SegmentedChoice.tsx"
import { ShortcutsPage } from "./ShortcutsPage.tsx"
import {
  decodeShape,
  decodeValues,
  extensionName,
  isDuration,
  matching,
  rowsOf,
  type SettingRow,
  type Shape,
  sectionDocs,
  sectioned,
  shownText,
  spoken,
  typed,
  unset,
} from "./settingRows.ts"
import {
  alsoOn,
  choicesFor,
  choicesOf,
  type Described,
  editedBy,
  editorsOf,
  MOZAIC,
  railsArgs,
  railsPayload,
  SHORTCUTS,
  tabsOf,
  themeChoicesFor,
} from "./settingsPage.ts"

type Save = (row: SettingRow, value: unknown) => void

const SUFFIXES: Record<string, string> = { percent: "%", pixels: "px" }

const PICKS: Record<string, "file" | "folder"> = { "file-path": "file", "folder-path": "folder" }

const decodeChoices = Schema.decodeUnknownSync(Schema.Array(ChoiceOption))

const decodeBlocks = Schema.decodeUnknownSync(Content)

const inner = (shape: Shape) => (shape.kind === "optional" ? shape.of : shape)

type ScreenProps = {
  connection: Connection
  place: SettingsPlace
  rail: ArrangedRail
  catalog: Described
  onClose: () => void
}

export function SettingsScreen({ connection, place, rail, catalog, onClose }: ScreenProps) {
  const [described, setDescribed] = useState<readonly DescribedSettings[]>()
  const [file, setFile] = useState<string>()
  const [chosen, setChosen] = useState(place.tab)
  const [query, setQuery] = useState(place.query ?? "")
  const [problem, setProblem] = useState<string>()
  const choiceTables = useAtomValue(settingChoicesTablesAtom)
  const editorTables = useAtomValue(settingEditorTablesAtom)
  const tabTables = useAtomValue(settingsTabTablesAtom)
  const alsoTables = useAtomValue(settingAlsoTablesAtom)
  const rails = railsArgs(rail.rails, rail.away, rail.hidden, catalog)

  useEffect(() => {
    Effect.runPromise(connection.listSettings()).then(
      (listed) => {
        setDescribed(listed.settings)
        setFile(listed.file)
      },
      (error: unknown) => setProblem(failure(error)),
    )
  }, [connection])

  const openPath = useAtomSet(pathWantedAtom)
  const openFile = (path: string) => {
    openPath({ path })
    onClose()
  }

  const save: Save = (row, value) => {
    setProblem(undefined)
    Effect.runPromise(connection.saveSetting(row.pkg, row.key, value)).catch((error: unknown) =>
      setProblem(failure(error)),
    )
  }

  const byPkg = new Map((described ?? []).map((one) => [one.pkg, one]))
  const tabs = tabsOf([...byPkg.keys()], tabTables)
  const titleOf = (pkg: string) => tabs.find((tab) => tab.pkg === pkg)?.title ?? extensionName(pkg)
  const ordered = tabs.flatMap(({ pkg }) => byPkg.get(pkg) ?? [])
  const selected = tabs.find(({ pkg }) => pkg === chosen) ?? tabs[0]
  const searching = query.trim() !== ""
  const picked = selected === undefined ? undefined : byPkg.get(selected.pkg)
  const shown = searching ? ordered : picked ? [picked] : []
  const also = searching || selected === undefined ? [] : alsoOn(alsoTables, selected.pkg)
  const section = (one: DescribedSettings, title: string, only?: ReadonlySet<string>) => (
    <ExtensionSettings
      key={`${one.pkg}${only ? "/also" : ""}`}
      connection={connection}
      described={one}
      title={title}
      only={only}
      query={query}
      searching={searching}
      choices={choicesOf(choiceTables, one.pkg)}
      editors={editorsOf(editorTables, one.pkg)}
      rails={rails}
      presets={searching || only || one.pkg === MOZAIC ? null : <PresetRow connection={connection} pkg={one.pkg} />}
      onSave={save}
    />
  )

  return (
    <DialogFrame
      title="Settings"
      hint="Mozaic's own settings and every installed extension's. Changes save to your settings.toml."
      problem={problem}
      wide
      onClose={onClose}
    >
      <div className="settings-bar">
        <input
          data-start
          className="settings-search"
          aria-label="Search settings"
          placeholder="Search settings"
          value={query}
          onChange={(event) => setQuery(event.currentTarget.value)}
        />
        {file && (
          <button type="button" className="btn sm" title={file} onClick={() => openFile(file)}>
            Open settings.toml
          </button>
        )}
      </div>
      {described === undefined ? (
        <p className="hint settings-loading">Loading…</p>
      ) : (
        <div className="settings-layout">
          <div className="settings-tabs" role="tablist" aria-orientation="vertical" aria-label="Settings">
            {tabs.map(({ pkg, title }) => (
              <button
                key={pkg}
                type="button"
                role="tab"
                className="settings-tab"
                aria-selected={!searching && pkg === selected?.pkg}
                onClick={() => {
                  setChosen(pkg)
                  setQuery("")
                }}
              >
                {title}
              </button>
            ))}
          </div>
          <div className="settings-pane" role="tabpanel" aria-label={searching ? "Results" : (selected?.title ?? "")}>
            {!searching && selected?.pkg === SHORTCUTS ? (
              <ShortcutsPage connection={connection} />
            ) : (
              <>
                {shown.map((one) => section(one, titleOf(one.pkg)))}
                {also.flatMap(({ pkg, keys }) => {
                  const from = byPkg.get(pkg)
                  return from ? [section(from, `From ${titleOf(pkg)}`, keys)] : []
                })}
              </>
            )}
          </div>
        </div>
      )}
    </DialogFrame>
  )
}

type ExtensionProps = {
  connection: Connection
  described: DescribedSettings
  title: string
  only?: ReadonlySet<string>
  query: string
  searching: boolean
  choices: readonly SettingChoices[]
  editors: readonly SettingEditor[]
  rails: RailsArgs
  presets: ReactNode
  onSave: Save
}

function ExtensionSettings({
  connection,
  described,
  title,
  only,
  query,
  searching,
  choices,
  editors,
  rails,
  presets,
  onSave,
}: ExtensionProps) {
  const held = useHeld(useAtomValue(extensionSettingsAtom(described.pkg)))
  const themes = useAtomValue(themesAtom)
  if (!held || !("value" in held)) return null
  const shape = decodeShape(described.shape)
  const all = rowsOf(described.pkg, shape, held.value, decodeValues(described.defaults))
  const found = matching(
    all.filter((row) => !only || only.has(row.key[0] ?? "")),
    query,
  )
  const edits = (editor: SettingEditor) => (row: SettingRow) => editedBy(editor).has(row.key[0] ?? "")
  const rows = found.filter((row) => !editors.some((editor) => edits(editor)(row)))
  const drawn = editors.filter((editor) => found.some(edits(editor)))
  if (rows.length === 0 && drawn.length === 0) return null
  return (
    <section className="settings-extension" aria-label={title}>
      <header className="settings-extension-head">
        <h4>{title}</h4>
        {!searching && !only && shape.doc && <p className="setting-doc">{shape.doc}</p>}
        {presets}
      </header>
      {sectioned(rows, sectionDocs(shape)).map((section) => (
        <div key={section.title} className="settings-section">
          {section.title && (
            <div className="settings-section-head">
              <h5>{section.title}</h5>
              {section.doc && <p className="setting-doc">{section.doc}</p>}
            </div>
          )}
          {section.rows.map((row) => {
            const asked = choicesFor(choices, row.key)
            const themed = described.pkg === CANVAS ? themeChoicesFor(themes, row.key) : undefined
            return (
              <SettingLine
                key={row.key.join(".")}
                row={row}
                control={
                  asked ? (
                    <AskedChoices asked={asked} row={row} onSave={onSave} />
                  ) : (
                    themed && <OneOf row={row} choices={themed} onSave={onSave} />
                  )
                }
                onSave={onSave}
              />
            )
          })}
        </div>
      ))}
      {drawn.map((editor) => (
        <DrawnSettings
          key={editor.request}
          connection={connection}
          pkg={described.pkg}
          editor={editor}
          payload={editor.rails ? railsPayload(rails) : "{}"}
          asOf={JSON.stringify(held.value)}
        />
      ))}
    </section>
  )
}

type DrawnProps = { connection: Connection; pkg: string; editor: SettingEditor; payload: string; asOf: string }

function DrawnSettings({ connection, pkg, editor, payload, asOf }: DrawnProps) {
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

function AskedChoices({ asked, row, onSave }: AskedProps) {
  const result = useAtomValue(answerOf(row.pkg, `${row.pkg}/${asked.request}`, "{}"))
  if (AsyncResult.isFailure(result)) return <Problem text={Cause.pretty(result.cause)} inline />
  if (!AsyncResult.isSuccess(result)) return <span className="hint">Loading…</span>
  const choices = new Map(decodeChoices(result.value).map(({ value, label }) => [value, label]))
  if (choices.size === 0 && (unset(row.value) || row.value === "")) {
    return <span className="hint">{asked.empty ?? "None yet"}</span>
  }
  if (row.shape.kind === "list") return <ManyOf row={row} choices={choices} onSave={onSave} />
  const listed = [...choices].map(([value, name]) => ({ value, name, description: null, group: null }))
  return <OneOf row={row} choices={listed} onSave={onSave} />
}

type OneOfProps = { row: SettingRow; choices: readonly DropdownChoice[]; onSave: Save }

function OneOf({ row, choices, onSave }: OneOfProps) {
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
      className="btn sm"
      onChoose={(value) => onSave(row, value)}
    >
      {choices.find(({ value }) => value === current)?.name ?? current}
    </Dropdown>
  )
}

type LineProps = { row: SettingRow; control?: ReactNode; onSave: Save }

function SettingLine({ row, control, onSave }: LineProps) {
  return (
    <div className="setting">
      <div className="setting-text">
        <span className="setting-label">
          {row.changed && <span className="dot warn" title="Changed from the default" aria-hidden="true" />}
          {row.label}
        </span>
        {row.doc && <span className="setting-doc">{row.doc}</span>}
      </div>
      <div className="setting-control">
        {control ?? <Control row={row} onSave={onSave} />}
        {row.changed && (
          <button
            type="button"
            className="btn sm ghost"
            aria-label={`Reset ${row.label} to its default`}
            onClick={() => onSave(row, null)}
          >
            Reset
          </button>
        )}
      </div>
    </div>
  )
}

function Control({ row, onSave }: { row: SettingRow; onSave: Save }) {
  const { shape } = row
  const kind = inner(shape).kind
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
  if (kind === "text" || kind === "number") return <Typed row={row} onSave={onSave} />
  if (shape.kind === "list" && shape.of.kind === "choice") {
    const choices = new Map(shape.of.options.map(({ value, name }) => [value, spoken(name)]))
    return <ManyOf row={row} choices={choices} onSave={onSave} />
  }
  if (shape.kind === "list" && shape.of.kind === "text") return <ListEditor row={row} onSave={onSave} />
  return unset(row.value) ? (
    <span className="hint">None set</span>
  ) : (
    <code className="setting-raw" title="Edit this one in settings.toml">
      {JSON.stringify(row.value)}
    </code>
  )
}

function Typed({ row, onSave }: { row: SettingRow; onSave: Save }) {
  const shown = shownText(row.value, row.unit)
  const [text, setText] = useState(shown)
  const [problem, setProblem] = useState<string>()
  const pick = row.unit === null ? undefined : PICKS[row.unit]
  const suffix = row.unit === null ? undefined : SUFFIXES[row.unit]

  useEffect(() => setText(shown), [shown])

  const commit = (next: string) => {
    if (next === shown) return
    try {
      onSave(row, typed(row.shape, next, row.unit))
      setProblem(undefined)
    } catch (error) {
      setProblem(failure(error))
    }
  }

  const choose = () => {
    if (!pick) return
    chooseFile(pick).then((path) => {
      if (path === null) return
      setText(path)
      commit(path)
    })
  }

  return (
    <>
      {problem && <Problem text={problem} inline />}
      <span className="setting-typed">
        <input
          className={
            pick ? "setting-field wide" : isDuration(row.unit) || suffix ? "setting-field short" : "setting-field"
          }
          aria-label={row.label}
          value={text}
          placeholder={isDuration(row.unit) ? "10s, 2m, 1h 30m" : undefined}
          onChange={(event) => setText(event.currentTarget.value)}
          onBlur={() => commit(text)}
          onKeyDown={(event) => {
            if (event.key === "Enter") commit(text)
          }}
        />
        {suffix && <span className="setting-suffix">{suffix}</span>}
      </span>
      {pick && (
        <button type="button" className="btn sm" onClick={choose}>
          Choose…
        </button>
      )}
    </>
  )
}

type ManyProps = { row: SettingRow; choices: ReadonlyMap<string, string>; onSave: Save }

function ManyOf({ row, choices, onSave }: ManyProps) {
  const picked = Array.isArray(row.value) ? row.value.map(String) : []
  const all = new Map([...choices, ...picked.filter((id) => !choices.has(id)).map((id) => [id, id] as const)])
  const names = picked.map((id) => all.get(id) ?? id)
  const toggle = (value: string) =>
    onSave(row, picked.includes(value) ? picked.filter((id) => id !== value) : [...picked, value])
  return (
    <Dropdown
      label={row.label}
      current={picked}
      choices={[...all].map(([value, name]) => ({ value, name, description: null, group: null }))}
      className="btn sm setting-many"
      onChoose={toggle}
    >
      <span className="setting-many-names">{names.length === 0 ? "None" : names.join(", ")}</span>
    </Dropdown>
  )
}

function ListEditor({ row, onSave }: { row: SettingRow; onSave: Save }) {
  const items = Array.isArray(row.value) ? row.value.map(String) : []
  const [adding, setAdding] = useState("")

  const add = () => {
    const item = adding.trim()
    if (item === "" || items.includes(item)) return
    onSave(row, [...items, item])
    setAdding("")
  }

  return (
    <span className="setting-list">
      {items.map((item) => (
        <span key={item} className="setting-item">
          <code className="setting-item-name">{item}</code>
          <button
            type="button"
            className="setting-remove"
            aria-label={`Remove ${item} from ${row.label}`}
            onClick={() =>
              onSave(
                row,
                items.filter((each) => each !== item),
              )
            }
          >
            ×
          </button>
        </span>
      ))}
      <input
        className="setting-field short"
        aria-label={`Add to ${row.label}`}
        placeholder="Add…"
        value={adding}
        onChange={(event) => setAdding(event.currentTarget.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") add()
        }}
      />
    </span>
  )
}
