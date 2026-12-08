import { Schema } from "effect"
import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react"
import { createPortal } from "react-dom"
import type { Connection } from "./connection.ts"
import { type Found, finding, folderOf, nameOf, pathOf } from "./finder.ts"
import { useReturnsFocus } from "./focus.ts"
import { LIST_FILES } from "./hosts.ts"
import { Problem } from "./Problem.tsx"
import { answered, failure } from "./requests.ts"

const decodeFiles = Schema.decodeUnknownSync(Schema.Array(Schema.String))

const filesIn = (connection: Connection, stream: string, folder: string): Promise<readonly Found[]> =>
  answered({ connection, stream }, LIST_FILES, JSON.stringify({ folder })).then((files) =>
    decodeFiles(files).map((file) => ({ folder, file })),
  )

type Props = {
  readonly connection: Connection
  readonly stream: string
  readonly folders: readonly string[]
  readonly onOpen: (path: string) => void
  readonly onClose: () => void
}

export function FileFinder({ connection, stream, folders, onOpen, onClose }: Props) {
  const [files, setFiles] = useState<readonly Found[]>()
  const [problem, setProblem] = useState<string>()
  const [query, setQuery] = useState("")
  const [at, setAt] = useState(0)
  const field = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const listId = useId()
  const shown = finding(files ?? [], query)
  const several = folders.length > 1

  useEffect(() => field.current?.focus(), [])
  useReturnsFocus()

  useEffect(() => {
    let current = true
    Promise.all(folders.map((folder) => filesIn(connection, stream, folder))).then(
      (listed) => current && setFiles(listed.flat()),
      (error: unknown) => current && setProblem(failure(error)),
    )
    return () => {
      current = false
    }
  }, [connection, stream, folders])

  useEffect(() => {
    if (at < 0) return
    list.current?.querySelector("[aria-selected='true']")?.scrollIntoView({ block: "nearest" })
  }, [at])

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    const picked = shown[at]
    if (event.key === "Escape") onClose()
    if (event.key === "ArrowDown") setAt((now) => Math.min(now + 1, shown.length - 1))
    if (event.key === "ArrowUp") setAt((now) => Math.max(now - 1, 0))
    if (event.key === "Enter" && picked) onOpen(pathOf(picked))
    if (event.key.startsWith("Arrow") || event.key === "Enter" || event.key === "Escape") event.preventDefault()
  }

  const empty =
    folders.length === 0
      ? "This workspace has no folders yet. Open a terminal in a repo, or add a folder in Files."
      : files === undefined
        ? "Listing files…"
        : "No file matches. Try fewer letters."

  return createPortal(
    <div className="scrim" onPointerDown={(event) => event.target === event.currentTarget && onClose()}>
      <div className="command-palette" role="dialog" aria-label="Open file">
        <input
          ref={field}
          className="palette-search"
          role="combobox"
          aria-expanded
          aria-controls={listId}
          aria-activedescendant={shown[at] ? `${listId}-${at}` : undefined}
          aria-label="A file's name"
          placeholder="A file's name"
          value={query}
          onChange={(event) => {
            setQuery(event.currentTarget.value)
            setAt(0)
          }}
          onKeyDown={onKeyDown}
        />
        <div ref={list} id={listId} className="palette-list" role="listbox" aria-label="Files">
          {shown.map((found, index) => (
            <button
              key={pathOf(found)}
              id={`${listId}-${index}`}
              type="button"
              tabIndex={-1}
              role="option"
              aria-selected={index === at}
              className="palette-item"
              onMouseEnter={() => setAt(index)}
              onClick={() => onOpen(pathOf(found))}
            >
              <span className="grow">{nameOf(found.file)}</span>
              <span className="hint">
                {[several ? nameOf(found.folder) : "", folderOf(found.file)].filter(Boolean).join("/")}
              </span>
            </button>
          ))}
          {shown.length === 0 && !problem && <p className="hint">{empty}</p>}
        </div>
        {problem && <Problem text={problem} className="palette-keys" />}
        <p className="hint palette-keys">
          <kbd>⏎</kbd> opens it · <kbd>Esc</kbd> closes
        </p>
      </div>
    </div>,
    document.body,
  )
}
