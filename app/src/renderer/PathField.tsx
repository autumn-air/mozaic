import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { listed, recentPathsAtom, workspacesAtom } from "./atoms.ts"
import { chooseFile } from "./bridge.ts"
import { useHeld } from "./held.ts"
import { Button } from "./kit/Button.tsx"
import { Combobox } from "./kit/Combobox.tsx"
import { pathChoices, remembered } from "./pathChoices.ts"

type Props = {
  label: string
  value: string
  unit: "file-path" | "folder-path"
  onChange: (value: string) => void
}

const PICKS = { "file-path": "file", "folder-path": "folder" } as const

export function PathField({ label, value, unit, onChange }: Props) {
  const recent = useAtomValue(recentPathsAtom(unit))
  const keep = useAtomSet(recentPathsAtom(unit))
  const folders = listed(useHeld(useAtomValue(workspacesAtom))).flatMap((workspace) => workspace.folders)

  const save = (path: string) => {
    keep(remembered(recent, path))
    onChange(path)
  }

  const choose = () =>
    chooseFile(PICKS[unit]).then((path) => {
      if (path !== null) save(path)
    })

  return (
    <span className="setting-typed">
      <Combobox
        label={label}
        value={value}
        choices={pathChoices(recent, folders, unit)}
        size="wide"
        code
        onChange={save}
      />
      <Button size="small" aria-label={`Choose ${label}`} onClick={choose}>
        Choose…
      </Button>
    </span>
  )
}
