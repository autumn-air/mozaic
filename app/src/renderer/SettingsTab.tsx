import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { Schema } from "effect"
import type { ReactNode } from "react"
import { type Rails as RailsArgs, SettingEditor } from "../generated/mozaic_ui.ts"
import type { DescribedSettings } from "../generated/mozaic_window.ts"
import {
  extensionSettingsAtom,
  presetsAtom,
  settingChoicesTablesAtom,
  settingEditorTablesAtom,
  settingGroupTablesAtom,
  settingRangeTablesAtom,
  settingRowTablesAtom,
  settingsFoldsAtom,
  settingsTabTablesAtom,
  themesAtom,
} from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { decodedTables } from "./contributions.ts"
import { useHeld } from "./held.ts"
import { PresetRow } from "./Presets.tsx"
import { presetsOf } from "./presets.ts"
import { ArrangedLine, DrawnSettings, type Save } from "./SettingControls.tsx"
import { decodeShape, decodeValues, rowsOf, sectionDocs } from "./settingRows.ts"
import {
  type ArrangedGroup,
  arrange,
  choicesOf,
  type Declared,
  groupsOf,
  type Line,
  railsPayload,
  rangesOf,
  rowSpecsOf,
  type Tab,
  tabsOf,
} from "./settingsPage.ts"

const decodeEditor = Schema.decodeUnknownSync(SettingEditor)

type TabProps = {
  connection: Connection
  tab: Tab
  byPkg: ReadonlyMap<string, DescribedSettings>
  rails: RailsArgs
  onSave: Save
}

type Values = ReadonlyMap<string, unknown>

type GatherProps = {
  pkgs: readonly string[]
  gathered: Values
  children: (values: Values) => ReactNode
}

function Gather({ pkgs, gathered, children }: GatherProps) {
  const [pkg, ...rest] = pkgs
  if (pkg === undefined) return children(gathered)
  return (
    <GatherOne pkg={pkg} rest={rest} gathered={gathered}>
      {children}
    </GatherOne>
  )
}

type GatherOneProps = Omit<GatherProps, "pkgs"> & { pkg: string; rest: readonly string[] }

function GatherOne({ pkg, rest, gathered, children }: GatherOneProps) {
  const held = useHeld(useAtomValue(extensionSettingsAtom(pkg)))
  const values = new Map(gathered)
  if (held && "value" in held) values.set(pkg, held.value)
  return (
    <Gather pkgs={rest} gathered={values}>
      {children}
    </Gather>
  )
}

export function SettingsTab({ connection, tab, byPkg, rails, onSave }: TabProps) {
  return (
    <Gather pkgs={[...byPkg.keys()]} gathered={new Map()}>
      {(values) => (
        <Arranged connection={connection} tab={tab} byPkg={byPkg} values={values} rails={rails} onSave={onSave} />
      )}
    </Gather>
  )
}

type Sectioned = { readonly title: string; readonly lines: readonly Line[] }

const bySection = (lines: readonly Line[]): readonly Sectioned[] => {
  const sections: { title: string; lines: Line[] }[] = []
  for (const line of lines) {
    const last = sections.at(-1)
    if (last && last.title === line.lead.section) last.lines.push(line)
    else sections.push({ title: line.lead.section, lines: [line] })
  }
  return sections
}

type ArrangedProps = TabProps & { values: Values }

function Arranged({ connection, tab, byPkg, values, rails, onSave }: ArrangedProps) {
  const tabTables = useAtomValue(settingsTabTablesAtom)
  const groupTables = useAtomValue(settingGroupTablesAtom)
  const rowTables = useAtomValue(settingRowTablesAtom)
  const choiceTables = useAtomValue(settingChoicesTablesAtom)
  const rangeTables = useAtomValue(settingRangeTablesAtom)
  const editorTables = useAtomValue(settingEditorTablesAtom)
  const presets = useAtomValue(presetsAtom)
  const themes = useAtomValue(themesAtom)
  const folds = useAtomValue(settingsFoldsAtom)
  const setFolds = useAtomSet(settingsFoldsAtom)
  const pkgs = [...byPkg.keys()]
  const titles = new Map(
    tabsOf(pkgs, tabTables).flatMap(({ title, order, pkgs: members }) =>
      members.map((pkg) => [pkg, { title, order }] as const),
    ),
  )
  const rows = new Map(
    pkgs.flatMap((pkg) => {
      const described = byPkg.get(pkg)
      return described && values.has(pkg)
        ? [[pkg, rowsOf(pkg, decodeShape(described.shape), values.get(pkg), decodeValues(described.defaults))] as const]
        : []
    }),
  )
  const editors: readonly Declared<SettingEditor>[] = decodedTables(editorTables, decodeEditor)
  const groups = arrange({
    title: tab.title,
    rows,
    titles,
    groups: groupsOf(groupTables),
    specs: rowSpecsOf(rowTables),
    editors,
  })
  const led = tab.pkgs.filter((pkg) => presetsOf(presets, pkg).length > 0)
  const docs = new Map(
    tab.pkgs.flatMap((pkg) => {
      const described = byPkg.get(pkg)
      return described ? [...sectionDocs(decodeShape(described.shape))] : []
    }),
  )
  const open = (group: ArrangedGroup) => folds.includes(`${tab.title}/${group.title}`)
  const toggled = (group: ArrangedGroup, now: boolean) => {
    const key = `${tab.title}/${group.title}`
    setFolds(now ? [...folds.filter((each) => each !== key), key] : folds.filter((each) => each !== key))
  }
  const drawGroup = (group: ArrangedGroup) => {
    const sections = bySection(group.lines)
    const same = (title: string) => title.toLowerCase() === group.title.toLowerCase()
    const intro = sections.find(({ title }) => same(title))
    const lines = sections.map((section) => (
      <div key={section.title} className="settings-section">
        {section.title !== "" && !same(section.title) && (
          <div className="settings-section-head">
            <h5>{section.title}</h5>
            {docs.get(section.title) && <p className="setting-doc">{docs.get(section.title)}</p>}
          </div>
        )}
        {section.lines.map((line) => (
          <ArrangedLine
            key={line.lead.key.join(".")}
            line={line}
            said={{ choices: choicesOf(choiceTables, line.lead.pkg), ranges: rangesOf(rangeTables, line.lead.pkg) }}
            themes={themes}
            onSave={onSave}
          />
        ))}
      </div>
    ))
    const drawn = group.editors.map((editor) => {
      const pkg = editors.find((each) => each.value === editor)?.pkg ?? ""
      return (
        <DrawnSettings
          key={editor.request}
          connection={connection}
          pkg={pkg}
          editor={editor}
          payload={editor.rails ? railsPayload(rails) : "{}"}
          asOf={JSON.stringify(values.get(pkg))}
        />
      )
    })
    return group.fold ? (
      <details
        key={group.title}
        className="settings-fold"
        open={open(group)}
        onToggle={(event) => toggled(group, event.currentTarget.open)}
      >
        <summary>{group.title}</summary>
        {lines}
        {drawn}
      </details>
    ) : (
      <section key={group.title} className="settings-group" aria-label={group.title}>
        <h4>{group.title}</h4>
        {intro && docs.get(intro.title) && <p className="setting-doc">{docs.get(intro.title)}</p>}
        {lines}
        {drawn}
      </section>
    )
  }
  return (
    <>
      {led.map((pkg) => (
        <PresetRow key={pkg} connection={connection} pkg={pkg} />
      ))}
      {groups.map(drawGroup)}
    </>
  )
}
