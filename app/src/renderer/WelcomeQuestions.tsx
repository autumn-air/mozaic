import { useAtomValue } from "@effect/atom-react"
import { Effect, Schema } from "effect"
import { AsyncResult } from "effect/reactivity"
import { useEffect, useState } from "react"
import type { DescribedSettings } from "../generated/mozaic_window.ts"
import {
  answerOf,
  extensionSettingsAtom,
  listed,
  openedAtom,
  settingChoicesTablesAtom,
  settingRangeTablesAtom,
  themesAtom,
  workspacesAtom,
} from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { useHeld } from "./held.ts"
import { CATALOG_INSTALLED } from "./hosts.ts"
import { Button } from "./kit/Button.tsx"
import { Field } from "./kit/Field.tsx"
import { PathField } from "./PathField.tsx"
import { addFolder } from "./panels.ts"
import { failure } from "./requests.ts"
import { OneOf, RowControl, type Said, type Save } from "./SettingControls.tsx"
import { SetupCheck } from "./SetupCheck.tsx"
import { decodeShape, decodeValues, rowsOf, type SettingRow } from "./settingRows.ts"
import { choicesFor, choicesOf, offeredChoices, rangesOf } from "./settingsPage.ts"
import { TuneNotice } from "./TuneNotice.tsx"
import { FIRST_SETTINGS, firstProviders, type Question, READY_PROMPT } from "./welcome.ts"

const LABELS = {
  theme: "Theme",
  font: "Terminal font",
  size: "Text size",
  agent: "Your agent",
} as const

const decodeInstalled = Schema.decodeUnknownSync(
  Schema.Array(Schema.Struct({ pkg: Schema.String, hears: Schema.Array(Schema.String) })),
)

const decodeAnswered = Schema.decodeUnknownSync(
  Schema.Array(Schema.Struct({ value: Schema.String, label: Schema.String })),
)

const useProviderChoices = (row: SettingRow, said: Said) => {
  const asked = choicesFor(said.choices, row.key)
  const checked = useAtomValue(answerOf(row.pkg, `${row.pkg}/${asked?.request ?? ""}`, "{}"))
  const installed = useAtomValue(answerOf("mozaic:catalog", CATALOG_INSTALLED, "{}"))
  const answered = AsyncResult.isSuccess(checked) ? decodeAnswered(checked.value) : []
  if (asked && answered.length > 0) return offeredChoices(asked, answered)
  return firstProviders(AsyncResult.isSuccess(installed) ? decodeInstalled(installed.value) : [])
}

function AgentControl({ row, said, onSave }: { row: SettingRow; said: Said; onSave: Save }) {
  return <OneOf row={row} choices={useProviderChoices(row, said)} onSave={onSave} />
}

export const useDescribed = (connection: Connection) => {
  const [described, setDescribed] = useState<readonly DescribedSettings[]>([])
  useEffect(() => {
    Effect.runPromise(connection.listSettings()).then(
      (listed) => setDescribed(listed.settings),
      () => undefined,
    )
  }, [connection])
  return described
}

type AskProps = { connection: Connection; described: readonly DescribedSettings[]; ask: Question }

function SettingQuestion({ connection, described, ask }: AskProps & { ask: keyof typeof FIRST_SETTINGS }) {
  const { pkg, key } = FIRST_SETTINGS[ask]
  const held = useHeld(useAtomValue(extensionSettingsAtom(pkg)))
  const themes = useAtomValue(themesAtom)
  const choices = useAtomValue(settingChoicesTablesAtom)
  const ranges = useAtomValue(settingRangeTablesAtom)
  const [problem, setProblem] = useState<string>()
  const one = described.find((each) => each.pkg === pkg)
  if (!one || !held || !("value" in held)) return null
  const found = rowsOf(pkg, decodeShape(one.shape), held.value, decodeValues(one.defaults)).find(
    (each) => each.key.join(".") === key,
  )
  if (!found) return null
  const row = { ...found, label: LABELS[ask] }
  const save: Save = (saved, value) => {
    setProblem(undefined)
    Effect.runPromise(connection.saveSetting(saved.pkg, saved.key, value)).catch((error: unknown) =>
      setProblem(failure(error)),
    )
  }
  const said = { choices: choicesOf(choices, pkg), ranges: rangesOf(ranges, pkg) }
  return (
    <Field label={LABELS[ask]} layout="row" className="welcome-question" problem={problem}>
      {ask === "agent" ? (
        <AgentControl row={row} said={said} onSave={save} />
      ) : (
        <RowControl row={row} said={said} themes={themes} onSave={save} />
      )}
    </Field>
  )
}

function FolderQuestion({ connection }: { connection: Connection }) {
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const opened = useHeld(useAtomValue(openedAtom))
  const current = opened && "value" in opened ? opened.value : null
  const folders = workspaces.find(({ workspace }) => workspace === current)?.folders ?? []
  const [problem, setProblem] = useState<string>()
  const add = (folder: string) => {
    if (current === null || folder.trim() === "") return
    setProblem(undefined)
    addFolder(connection, current, folder.trim()).catch((error: unknown) => setProblem(failure(error)))
  }
  return (
    <Field label="Your first project" layout="row" className="welcome-question" problem={problem}>
      <PathField label="Your first project" value={folders[0] ?? ""} unit="folder-path" onChange={add} />
    </Field>
  )
}

function BuildQuestion({ onAsk }: { onAsk: ((text: string) => void) | undefined }) {
  const [text, setText] = useState(READY_PROMPT)
  return (
    <div className="welcome-question welcome-build">
      <textarea
        className="kit-form-text"
        aria-label="What should it do?"
        rows={3}
        value={text}
        onChange={(event) => setText(event.currentTarget.value)}
      />
      {onAsk && (
        <Button emphasis="primary" size="small" disabled={text.trim() === ""} onClick={() => onAsk(text)}>
          Ask your agent
        </Button>
      )}
    </div>
  )
}

type Props = {
  connection: Connection
  described: readonly DescribedSettings[]
  asks: readonly Question[]
  onAsk: ((text: string) => void) | undefined
}

export function WelcomeQuestions({ connection, described, asks, onAsk }: Props) {
  return (
    <div className="welcome-questions">
      {asks.map((ask) => {
        if (ask === "setup") return <SetupCheck key={ask} />
        if (ask === "tuneUps") return <TuneNotice key={ask} connection={connection} />
        if (ask === "folder") return <FolderQuestion key={ask} connection={connection} />
        if (ask === "build") return <BuildQuestion key={ask} onAsk={onAsk} />
        return <SettingQuestion key={ask} connection={connection} described={described} ask={ask} />
      })}
    </div>
  )
}
