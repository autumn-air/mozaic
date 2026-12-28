import { type ReactNode, useRef, useState } from "react"
import type { Asked } from "../generated/mozaic_ui.ts"
import { PencilIcon } from "./icons.tsx"
import { NameField } from "./NameField.tsx"

export type Renaming = (asked: Asked, text: string) => unknown

type Props = {
  asked: Asked | null
  title: string
  onRename: Renaming
  children: ReactNode
}

const FIELD = "name-field kit-rename-field"

export function Renamable({ asked, title, onRename, children }: Props) {
  const [editing, setEditing] = useState(false)
  const back = useRef(false)
  if (asked === null) return children
  const closed = () => {
    back.current = document.activeElement?.matches(".kit-rename-field") === true
    setEditing(false)
  }
  if (editing)
    return (
      <NameField
        initial={title}
        placeholder={asked.placeholder}
        className={FIELD}
        onDone={(text) => {
          closed()
          onRename(asked, text)
        }}
        onCancel={closed}
      />
    )
  return (
    <div className="kit-renamable">
      {children}
      <button
        ref={(node) => {
          if (node === null || !back.current) return
          back.current = false
          node.focus({ preventScroll: true })
        }}
        type="button"
        className="kit-rename"
        aria-label={`Rename ${title}`}
        onClick={() => setEditing(true)}
      >
        <PencilIcon />
      </button>
    </div>
  )
}
