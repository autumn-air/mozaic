import { useAtomValue } from "@effect/atom-react"
import { useState } from "react"
import { MENU_COMMANDS } from "../main/shortcuts.ts"
import { settingValuesAtom } from "./atoms.ts"
import { sendShortcuts } from "./bridge.ts"
import { Button } from "./kit/Button.tsx"
import { MOZAIC } from "./settingsPage.ts"
import { recorded, shortcutsIn, shownKeys, stilled } from "./shortcutKeys.ts"

const ALL = MENU_COMMANDS.flatMap(({ commands }) => commands)

type Props = { label: string; keys: string; onRecorded: (keys: string) => void }

export function KeyRecorder({ label, keys, onRecorded }: Props) {
  const chosen = shortcutsIn(useAtomValue(settingValuesAtom(MOZAIC)))
  const [listening, setListening] = useState(false)

  const listen = (on: boolean) => {
    setListening(on)
    sendShortcuts(on ? stilled(ALL) : chosen)
  }

  return (
    <Button
      size="small"
      className="shortcut-keys"
      aria-label={`${label}: ${listening ? "press the new keys" : shownKeys(keys)}`}
      aria-pressed={listening}
      onClick={() => listen(!listening)}
      onBlur={() => listening && listen(false)}
      onKeyDown={(event) => {
        if (!listening) return
        event.preventDefault()
        event.stopPropagation()
        if (event.key === "Escape") return listen(false)
        const pressed = recorded(event)
        if (pressed === null) return
        listen(false)
        onRecorded(pressed)
      }}
    >
      {listening ? "Press keys…" : <kbd>{shownKeys(keys)}</kbd>}
    </Button>
  )
}
