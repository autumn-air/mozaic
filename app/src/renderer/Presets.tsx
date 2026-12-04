import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { Effect } from "effect"
import { useState } from "react"
import { AskButton } from "./AskButton.tsx"
import { presetsAtom, presetTablesAtom, settingValuesAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { Dropdown, type DropdownChoice } from "./Dropdown.tsx"
import { NameField } from "./NameField.tsx"
import { Problem } from "./Problem.tsx"
import { inEffect, presetsOf } from "./presets.ts"

const YOURS: readonly DropdownChoice[] = [
  { value: "rename", name: "Rename…", description: null, group: null },
  { value: "remove", name: "Move to Trash", description: null, group: null },
]

const failure = (error: unknown) => (error instanceof Error ? error.message : String(error))

export const applyPreset = (connection: Connection, pkg: string, preset: string) =>
  Effect.runPromise(connection.applyPreset(pkg, preset)).then(
    () => undefined,
    (error: unknown) => failure(error),
  )

export function PresetRow({ connection, pkg }: { connection: Connection; pkg: string }) {
  const presets = presetsOf(useAtomValue(presetsAtom), pkg)
  const values = useAtomValue(settingValuesAtom(pkg))
  const setTables = useAtomSet(presetTablesAtom)
  const [renaming, setRenaming] = useState<string>()
  const [problem, setProblem] = useState<string>()

  const changed = (change: Effect.Effect<unknown, unknown>) =>
    Effect.runPromise(change)
      .then(() => Effect.runPromise(connection.listContributions("preset")))
      .then(
        (tables) => {
          setTables(tables)
          setProblem(undefined)
          return true
        },
        (error: unknown) => {
          setProblem(failure(error))
          return false
        },
      )

  return (
    <div className="preset-row">
      <span className="preset-label">Presets</span>
      {presets.map((preset) =>
        renaming === preset.id ? (
          <NameField
            key={preset.id}
            initial={preset.name}
            placeholder="Preset name"
            onDone={(name) => {
              setRenaming(undefined)
              changed(connection.renamePreset(pkg, preset.id, name))
            }}
            onCancel={() => setRenaming(undefined)}
          />
        ) : (
          <span key={preset.id} className="preset">
            <button
              type="button"
              className="btn sm"
              aria-pressed={inEffect(preset, values)}
              title={preset.description ?? undefined}
              onClick={() => applyPreset(connection, pkg, preset.id).then(setProblem)}
            >
              {preset.name}
              {inEffect(preset, values) && <span className="preset-yours">in use</span>}
              {preset.yours && <span className="preset-yours">yours</span>}
            </button>
            {preset.yours && (
              <Dropdown
                label={`${preset.name} actions`}
                name={`Actions for ${preset.name}`}
                current=""
                choices={YOURS}
                className="btn sm ghost"
                onChoose={(chosen) =>
                  chosen === "rename" ? setRenaming(preset.id) : changed(connection.removePreset(pkg, preset.id))
                }
              >
                {null}
              </Dropdown>
            )}
          </span>
        ),
      )}
      <AskButton
        label="Save as preset…"
        placeholder="Preset name"
        className="btn sm ghost"
        onSend={(named) => changed(connection.savePreset(pkg, named))}
      />
      {problem && <Problem text={problem} inline />}
    </div>
  )
}
