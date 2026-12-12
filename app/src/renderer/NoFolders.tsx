import { useState } from "react"
import { Glyph } from "./fileIcons.tsx"
import { Button } from "./kit/Button.tsx"
import { PathField } from "./PathField.tsx"

const ADD = "M8 2.5a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11zM8 5.5v5M5.5 8h5"

type Props = { onAdd: (folder: string) => void }

export function NoFolders({ onAdd }: Props) {
  const [folder, setFolder] = useState("")
  const add = () => {
    onAdd(folder.trim())
    setFolder("")
  }
  return (
    <div className="no-folders-add">
      <PathField label="Folder" value={folder} unit="folder-path" onChange={setFolder} />
      <Button emphasis="primary" icon={<Glyph d={ADD} />} disabled={folder.trim() === ""} onClick={add}>
        Add folder
      </Button>
    </div>
  )
}
