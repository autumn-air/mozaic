import { useAtomValue } from "@effect/atom-react"
import { Effect } from "effect"
import { useState } from "react"
import { keysFor, MENU_COMMANDS, type MenuCommand } from "../main/shortcuts.ts"
import { settingValuesAtom } from "./atoms.ts"
import { sendShortcuts } from "./bridge.ts"
import type { Connection } from "./connection.ts"
import { Button } from "./kit/Button.tsx"
import { tip } from "./kit/tip.ts"
import { Problem } from "./Problem.tsx"
import { failure } from "./requests.ts"
import { MOZAIC } from "./settingsPage.ts"
import { clashes, recorded, shortcutsIn, shownKeys, stilled } from "./shortcutKeys.ts"

const ALL = MENU_COMMANDS.flatMap(({ commands }) => commands)

export function ShortcutsPage({ connection }: { connection: Connection }) {
  const chosen = shortcutsIn(useAtomValue(settingValuesAtom(MOZAIC)))
  const [recording, setRecording] = useState<string>()
  const [problem, setProblem] = useState<string>()

  const record = (command: string | undefined) => {
    setRecording(command)
    sendShortcuts(command === undefined ? chosen : stilled(ALL))
  }

  const save = (command: MenuCommand, keys: string | null) => {
    record(undefined)
    setProblem(undefined)
    Effect.runPromise(connection.saveSetting(MOZAIC, ["shortcuts", command.command], keys)).catch((error: unknown) =>
      setProblem(failure(error)),
    )
  }

  return (
    <section className="settings-extension" aria-label="Shortcuts">
      <header className="settings-extension-head">
        <h4>Shortcuts</h4>
        <p className="setting-doc">
          The menu bar's shortcuts. Click one and press the keys you want, with ⌘, ⌥, or ⌃ held; Escape keeps it as it
          was. They save to settings.toml under [shortcuts].
        </p>
      </header>
      {MENU_COMMANDS.map(({ menu, commands }) => (
        <div key={menu} className="settings-section">
          <div className="settings-section-head">
            <h5>{menu}</h5>
          </div>
          {commands.map((command) => {
            const keys = keysFor(command, chosen)
            const changed = command.command in chosen
            const others = clashes(ALL, chosen, command)
            const listening = recording === command.command
            return (
              <div key={command.command} className="setting">
                <div className="setting-text">
                  <span className="setting-label">
                    {changed && <span className="dot warn" {...tip("Changed from the default")} aria-hidden="true" />}
                    {command.label}
                  </span>
                  {others.length > 0 && (
                    <span className="setting-doc status warn">
                      Also {others.map(({ label }) => label).join(" and ")}; the menu takes the first.
                    </span>
                  )}
                </div>
                <div className="setting-control">
                  <Button
                    size="small"
                    className="shortcut-keys"
                    aria-label={`${command.label}: ${listening ? "press the new keys" : shownKeys(keys)}`}
                    aria-pressed={listening}
                    onClick={() => record(listening ? undefined : command.command)}
                    onBlur={() => listening && record(undefined)}
                    onKeyDown={(event) => {
                      if (!listening) return
                      event.preventDefault()
                      event.stopPropagation()
                      if (event.key === "Escape") return record(undefined)
                      const pressed = recorded(event)
                      if (pressed !== null) save(command, pressed)
                    }}
                  >
                    {listening ? "Press keys…" : <kbd>{shownKeys(keys)}</kbd>}
                  </Button>
                  {changed && (
                    <Button
                      emphasis="quiet"
                      size="small"
                      aria-label={`Reset ${command.label} to ${shownKeys(command.keys)}`}
                      onClick={() => save(command, null)}
                    >
                      Reset
                    </Button>
                  )}
                </div>
              </div>
            )
          })}
        </div>
      ))}
      {problem && <Problem text={problem} />}
    </section>
  )
}
