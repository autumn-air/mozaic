import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useRef, useState } from "react"
import type { Thread } from "../generated/mozaic_threads.ts"
import {
  aboutAtom,
  listed,
  lostThreadsAtom,
  openThreadsAtom,
  panelThreadsAtom,
  resolvedShownAtom,
  workspacesAtom,
  workspaceThreadsAtom,
} from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { useAnchored } from "./fitted.ts"
import { useHeld } from "./held.ts"
import { SHOW_THREAD } from "./hosts.ts"
import { Badge } from "./kit/Badge.tsx"
import { tip } from "./kit/tip.ts"
import { Overlay } from "./Overlay.tsx"
import { panelTitle } from "./panelTypes.tsx"
import { type Chip, chipOf, countOf, type Found, openCount, subjectStream, whereIs } from "./threads.ts"
import { useWindowRequest } from "./useWindowRequest.ts"

const CHIP_WORDS: Record<Chip, string> = { answering: "answering…", answered: "answered" }

const RESOLVED = "resolved"

const LOST = "lost its place"

const comments = (count: number) => `${count} comment${count === 1 ? "" : "s"}`

export const stateOf = (thread: Thread, lost: boolean): string => {
  if (thread.resolved) return RESOLVED
  if (lost) return LOST
  if (thread.answering) return CHIP_WORDS.answering
  if (thread.unread) return `${CHIP_WORDS.answered} ●`
  return comments(countOf([thread]))
}

const toneOf = (thread: Thread, lost: boolean) => {
  if (lost && !thread.resolved) return "lost"
  return thread.answering ? "answering" : thread.unread ? "answered" : "quiet"
}

function Row({
  found,
  lost,
  onChoose,
}: {
  found: Found
  lost: boolean
  onChoose: (found: Found, button: HTMLElement) => void
}) {
  const { thread } = found
  return (
    <button
      type="button"
      className={`thread-list-row ${toneOf(thread, lost)}${thread.resolved ? " done" : ""}`}
      onClick={(event) => onChoose(found, event.currentTarget)}
    >
      <span className="thread-list-state">
        <span aria-hidden="true">💬</span> {stateOf(thread, lost)}
      </span>
      <q>{thread.quote}</q>
    </button>
  )
}

function PanelList({
  panel,
  found,
  anchor,
  onClose,
}: {
  panel: string
  found: readonly Found[]
  anchor: HTMLElement
  onClose: () => void
}) {
  const lost = useAtomValue(lostThreadsAtom(panel))
  const shown = useAtomValue(resolvedShownAtom(panel))
  const setShown = useAtomSet(resolvedShownAtom(panel))
  const setOpen = useAtomSet(openThreadsAtom)
  const box = useRef<HTMLDivElement>(null)
  const { left, top, bottom } = anchor.getBoundingClientRect()
  const placed = useAnchored(box, { left, top, bottom })
  const resolved = found.filter(({ thread }) => thread.resolved).length
  const rows = found.filter(({ thread }) => shown || !thread.resolved)
  const choose = (chosen: Found, button: HTMLElement) => {
    const at = button.getBoundingClientRect()
    if (chosen.thread.resolved) setShown(true)
    setOpen({
      panel,
      subject: chosen.subject,
      threads: [chosen.thread.id],
      anchor: { left: at.left, top: at.top, bottom: at.bottom },
      reveal: true,
    })
    onClose()
    requestAnimationFrame(() =>
      document.querySelector(`[data-thread="${CSS.escape(chosen.subject)}"]`)?.scrollIntoView({ block: "nearest" }),
    )
  }
  return (
    <Overlay layer="popover" onDismiss={onClose} keeps=".thread-list-button">
      <div ref={box} className="thread-list" role="dialog" aria-label="Threads in this panel" style={placed}>
        {rows.map((each) => (
          <Row key={each.thread.id} found={each} lost={lost.includes(each.thread.id)} onChoose={choose} />
        ))}
        {resolved > 0 && (
          <button type="button" className="thread-list-toggle" aria-pressed={shown} onClick={() => setShown(!shown)}>
            {shown ? "Hide resolved" : `Show resolved (${resolved})`}
          </button>
        )}
      </div>
    </Overlay>
  )
}

export function ThreadsButton({ panel }: { panel: string }) {
  const found = useAtomValue(panelThreadsAtom(panel))
  const [anchor, setAnchor] = useState<HTMLElement | null>(null)
  const button = useRef<HTMLButtonElement>(null)
  if (found.length === 0) return null
  const open = found.filter(({ thread }) => !thread.resolved).map(({ thread }) => thread)
  const chip = chipOf(open)
  const count = openCount(found)
  return (
    <>
      <button
        ref={button}
        type="button"
        className={`thread-list-button${chip === null ? "" : ` ${chip}`}`}
        aria-label={`Threads · ${count} open${chip === null ? "" : `, ${CHIP_WORDS[chip]}`}`}
        aria-haspopup="dialog"
        aria-expanded={anchor !== null}
        onClick={() => setAnchor(anchor === null ? button.current : null)}
      >
        {chip === null ? (
          <>
            <span aria-hidden="true">💬</span> {count}
          </>
        ) : (
          <Badge
            text={chip === "answered" ? `${CHIP_WORDS[chip]} ●` : CHIP_WORDS[chip]}
            tone={chip === "answered" ? "info" : "idle"}
            icon="💬"
            className={`thread-chip ${chip}`}
            {...tip(CHIP_WORDS[chip])}
          />
        )}
      </button>
      {anchor !== null && <PanelList panel={panel} found={found} anchor={anchor} onClose={() => setAnchor(null)} />}
    </>
  )
}

function AppRow({
  found: { subject, panel, thread, place },
  title,
  onChoose,
}: {
  found: Found
  title: string
  onChoose: (thread: string, subject: string) => void
}) {
  const lost = useAtomValue(lostThreadsAtom(panel)).includes(thread.id)
  return (
    <button
      type="button"
      className={`thread-list-row ${toneOf(thread, lost)}${thread.resolved ? " done" : ""}`}
      onClick={() => onChoose(thread.id, subject)}
    >
      <span className="thread-list-state">
        <span aria-hidden="true">💬</span> {stateOf(thread, lost)}
      </span>
      <q>{thread.quote}</q>
      <span className="thread-list-where">{whereIs(title, place)}</span>
    </button>
  )
}

export function ThreadsApp({ connection }: { connection: Connection }) {
  const found = useAtomValue(workspaceThreadsAtom)
  const abouts = useAtomValue(aboutAtom)
  const spaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const [problem, setProblem] = useState<string | null>(null)
  const show = useWindowRequest(connection, setProblem)
  const kinds = new Map(spaces.flatMap(({ panels }) => panels.map(({ panel, kind }) => [panel, kind] as const)))
  if (found.length === 0)
    return (
      <p className="hint thread-app-empty">
        No threads in this workspace yet. Select words in a file, a sketch or Claude's answer, right-click, and choose
        Agent ▸ Start a thread…
      </p>
    )
  return (
    <div className="thread-app">
      {problem !== null && (
        <p className="hint" role="alert">
          {problem}
        </p>
      )}
      {found.map((each) => (
        <AppRow
          key={each.thread.id}
          found={each}
          title={panelTitle(kinds.get(each.panel) ?? "", abouts.get(each.panel))}
          onChoose={(thread, subject) => {
            setProblem(null)
            show(SHOW_THREAD, JSON.stringify({ thread, strm: subjectStream(subject) }))
          }}
        />
      ))}
    </div>
  )
}
