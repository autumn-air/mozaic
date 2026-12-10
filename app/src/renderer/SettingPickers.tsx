import { useAtomValue } from "@effect/atom-react"
import { useState } from "react"
import { swatchesAtom } from "./atoms.ts"
import { Dropdown, type DropdownChoice } from "./Dropdown.tsx"
import { FontSample } from "./FontSample.tsx"
import { fontFace, installedFonts } from "./fonts.ts"
import { KeyRecorder } from "./KeyRecorder.tsx"
import { Swatches } from "./kit/Swatches.tsx"
import type { SettingRow } from "./settingRows.ts"

type Save = (row: SettingRow, value: unknown) => void

type Props = { row: SettingRow; onSave: Save }

const DEFAULT = "Default"

const textOf = (row: SettingRow) => (typeof row.value === "string" ? row.value : "")

export function FontChoice({ row, onSave }: Props) {
  const [fonts, setFonts] = useState<readonly DropdownChoice[]>([])
  const current = textOf(row)
  const listed = fonts.some(({ value }) => value === current) || current === ""
  const choices = listed
    ? fonts
    : [{ value: current, name: current, description: null, group: null, face: fontFace(current) }, ...fonts]
  const opened = () =>
    installedFonts().then((found) =>
      setFonts(
        found.map(({ family, group }) => ({
          value: family,
          name: family,
          description: null,
          group,
          face: fontFace(family),
        })),
      ),
    )
  return (
    <Dropdown
      label={row.label}
      current={current}
      choices={choices}
      emphasis="secondary"
      className="setting-font"
      onOpen={opened}
      onChoose={(value) => onSave(row, value)}
    >
      {current !== "" && <FontSample face={fontFace(current)} />}
      {current === "" ? DEFAULT : current}
    </Dropdown>
  )
}

export function ColorChoice({ row, onSave }: Props) {
  const swatches = useAtomValue(swatchesAtom)
  return <Swatches label={row.label} value={textOf(row)} swatches={swatches} onChange={(value) => onSave(row, value)} />
}

export function ShortcutChoice({ row, onSave }: Props) {
  return <KeyRecorder label={row.label} keys={textOf(row)} onRecorded={(keys) => onSave(row, keys)} />
}
