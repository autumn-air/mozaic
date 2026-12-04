import { useEffect, useId, useRef, useState } from "react"
import type { Entry } from "../generated/mozaic_ui.ts"
import type { RowItem } from "./atoms.ts"
import { Submenu } from "./ChoiceMenu.tsx"
import type { Connection } from "./connection.ts"
import { densities, useDensity, useSetDensity } from "./density.ts"
import { home } from "./home.ts"
import { MenuBox } from "./MenuBox.tsx"
import { MenuHeading } from "./MenuParts.tsx"
import { NestedEntry } from "./NestedMenu.tsx"
import { tilde } from "./output.ts"
import { entriesAnswered, failure } from "./requests.ts"
import { headingsOf } from "./terminalRow.ts"

type Run = (pkg: string, entry: Entry) => void

type SectionProps = {
  connection: Connection
  stream: string
  row: RowItem
  heading: string | null
  run: Run
  onChosen: () => void
  onProblem: (problem: string) => void
}

function Heading({ text }: { text: string }) {
  return (
    <div className="option-group" role="presentation">
      {text}
    </div>
  )
}

function Section({ connection, stream, row, heading, run, onChosen, onProblem }: SectionProps) {
  const { pkg, item } = row
  const [more, setMore] = useState<readonly Entry[]>([])
  useEffect(() => {
    if (item.more === null) return
    entriesAnswered({ connection, stream }, `${pkg}/${item.more}`).then(setMore, (error: unknown) =>
      onProblem(failure(error)),
    )
  }, [connection, stream, pkg, item.more, onProblem])
  const entries = [...item.menu, ...more]
  return (
    <>
      {heading !== null && <Heading text={heading} />}
      {item.placing?.inline === true ? (
        entries.map((entry) => (
          <NestedEntry key={entry.label} entry={entry} run={(chosen) => run(pkg, chosen)} onChosen={onChosen} />
        ))
      ) : (
        <Submenu
          label={tilde(item.text, home)}
          value={item.detail}
          heading={null}
          choices={entries.map((entry) => ({
            label: entry.label,
            description: entry.description,
            current: entry.current,
            run: () => run(pkg, entry),
          }))}
          onChosen={onChosen}
        />
      )}
    </>
  )
}

function Stream({ stream, onChosen }: { stream: string; onChosen: () => void }) {
  const density = useDensity(stream)
  const setDensity = useSetDensity(stream)
  return (
    <>
      <Heading text="Stream" />
      {densities.map(({ value, name, description }) => (
        <button
          key={value}
          type="button"
          role="menuitemradio"
          aria-checked={value === density}
          className="option-choice"
          onClick={() => {
            onChosen()
            setDensity(value)
          }}
        >
          <span className="option-name">{name}</span>
          <span className="option-description">{description}</span>
        </button>
      ))}
    </>
  )
}

type Props = {
  connection: Connection
  stream: string
  head: RowItem | undefined
  rows: readonly RowItem[]
  run: Run
  onProblem: (problem: string) => void
}

export function TerminalMenu({ connection, stream, head, rows, run, onProblem }: Props) {
  const [anchor, setAnchor] = useState<DOMRect | null>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const id = useId()
  const shut = () => setAnchor(null)
  const name = head?.item.text ?? "Terminal"
  const path = head?.item.placing?.hover ?? null
  const where = path === null ? null : tilde(path, home)
  const headings = headingsOf(rows)

  return (
    <>
      <button
        ref={trigger}
        type="button"
        className="segment terminal-folder"
        aria-haspopup="menu"
        aria-expanded={anchor !== null}
        aria-label={`${name}: the terminal's menu`}
        title={where ?? name}
        data-menu-trigger={id}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => setAnchor(anchor ? null : (trigger.current?.getBoundingClientRect() ?? null))}
      >
        {name}
        <span aria-hidden="true">▾</span>
      </button>
      {anchor && (
        <MenuBox
          label={`${name} terminal`}
          className="option-menu floating-menu nested-menu terminal-menu"
          placed={{ below: anchor }}
          keeps={`[data-menu-trigger="${CSS.escape(id)}"]`}
          onClose={shut}
        >
          <MenuHeading heading={{ name, detail: where }} />
          {head?.item.menu.map((entry) => (
            <NestedEntry key={entry.label} entry={entry} run={(chosen) => run(head.pkg, chosen)} onChosen={shut} />
          ))}
          {rows.map((row, at) => (
            <Section
              key={`${row.pkg}\n${row.item.text}\n${row.item.detail}`}
              connection={connection}
              stream={stream}
              row={row}
              heading={headings[at] ?? null}
              run={run}
              onChosen={shut}
              onProblem={onProblem}
            />
          ))}
          <Stream stream={stream} onChosen={shut} />
        </MenuBox>
      )}
    </>
  )
}
