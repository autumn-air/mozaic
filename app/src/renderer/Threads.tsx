import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { type KeyboardEvent, useEffect, useEffectEvent, useRef, useState } from "react"
import { createPortal } from "react-dom"
import type { Thread } from "../generated/mozaic_threads.ts"
import {
  editorTextAtom,
  openThreadsAtom,
  panelSubjectsAtom,
  resolvedShownAtom,
  sectionContentAtom,
  threadsOfAtom,
} from "./atoms.ts"
import { useAway } from "./away.ts"
import type { Connection } from "./connection.ts"
import { useAnchored } from "./fitted.ts"
import { useTakesFocus } from "./focus.ts"
import { useHeld } from "./held.ts"
import { SEE_THREAD, THREAD_CARD } from "./hosts.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { requested } from "./requests.ts"
import { type Chip, chipOf, countOf, groupedByWords, placeThreads, subjectStream, textMap } from "./threads.ts"

const PKG = "mozaic:threads"
const TINT = "thread-tint"
const OPEN_TINT = "thread-open"
const BOX_WIDTH = 380

const frameOf = (panel: string) =>
  [...document.querySelectorAll<HTMLElement>(`[data-panel="${CSS.escape(panel)}"]`)].find(
    (frame) => frame.getClientRects().length > 0,
  )

const highlight = (name: string, ranges: readonly Range[]) => {
  if (typeof CSS === "undefined" || !("highlights" in CSS)) return
  if (ranges.length === 0) CSS.highlights.delete(name)
  else CSS.highlights.set(name, new Highlight(...ranges))
}

const tinted = new Map<string, { tint: Range[]; open: Range[] }>()

const retinted = (panel: string, tint: Range[], open: Range[]) => {
  if (tint.length === 0 && open.length === 0) tinted.delete(panel)
  else tinted.set(panel, { tint, open })
  highlight(
    TINT,
    [...tinted.values()].flatMap((each) => each.tint),
  )
  highlight(
    OPEN_TINT,
    [...tinted.values()].flatMap((each) => each.open),
  )
}

type Spot = { readonly key: string; readonly threads: readonly Thread[]; readonly left: number; readonly top: number }

type Measured = {
  readonly spots: readonly Spot[]
  readonly lost: readonly Thread[]
  readonly strip: DOMRect | null
  readonly inEditor: boolean
}

const measure = (panel: string, threads: readonly Thread[], resolved: boolean, open: readonly string[]): Measured => {
  const frame = frameOf(panel)
  if (frame === undefined) {
    retinted(panel, [], [])
    return { spots: [], lost: [], strip: null, inEditor: false }
  }
  const inEditor = frame.querySelector(".cm-editor") !== null
  const header = frame.querySelector(":scope > header")?.getBoundingClientRect()
  const bounds = frame.getBoundingClientRect()
  const top = header?.bottom ?? bounds.top
  const map = textMap(frame)
  const { placed, lost } = placeThreads(inEditor ? "" : map.text, threads, resolved)
  const tint: Range[] = []
  const tintOpen: Range[] = []
  const spots = groupedByWords(placed).flatMap(({ key, found }) => {
    const [first] = found
    const range = first === undefined ? null : map.range(first.from, first.to)
    if (first === undefined || range === null) return []
    const own = found.map((each) => each.thread)
    ;(own.some((thread) => open.includes(thread.id)) ? tintOpen : tint).push(range)
    const rects = [...range.getClientRects()]
    const end = rects[rects.length - 1]
    if (end === undefined || end.bottom < top || end.top > bounds.bottom) return []
    return [{ key, threads: own, left: end.right, top: end.top }]
  })
  retinted(panel, tint, tintOpen)
  return { spots, lost, strip: new DOMRect(bounds.left, top, bounds.width, 0), inEditor }
}

const useMeasured = (panel: string, threads: readonly Thread[], resolved: boolean, open: readonly string[]) => {
  const [measured, setMeasured] = useState<Measured>({ spots: [], lost: [], strip: null, inEditor: false })
  const opened = open.join()
  const redo = useEffectEvent(() => setMeasured(measure(panel, threads, resolved, open)))

  useEffect(() => {
    let frame = 0
    const schedule = () => {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(redo)
    }
    const root = frameOf(panel)
    const changes = new MutationObserver(schedule)
    if (root) changes.observe(root, { childList: true, subtree: true, characterData: true })
    addEventListener("scroll", schedule, true)
    addEventListener("resize", schedule)
    return () => {
      cancelAnimationFrame(frame)
      changes.disconnect()
      removeEventListener("scroll", schedule, true)
      removeEventListener("resize", schedule)
      retinted(panel, [], [])
    }
  }, [panel])

  useEffect(() => {
    const frame = requestAnimationFrame(() =>
      setMeasured(measure(panel, threads, resolved, opened === "" ? [] : opened.split(","))),
    )
    return () => cancelAnimationFrame(frame)
  }, [panel, threads, resolved, opened])

  return measured
}

const label = (count: number) => `${count} comment${count === 1 ? "" : "s"}`

function Count({ spot, panel, subject }: { spot: Spot; panel: string; subject: string }) {
  const setOpen = useAtomSet(openThreadsAtom)
  const count = countOf(spot.threads)
  return (
    <button
      type="button"
      className="thread-count"
      aria-label={`Open thread · ${label(count)}`}
      style={{ left: spot.left + 3, top: spot.top }}
      onClick={(event) => {
        const { left, bottom, top } = event.currentTarget.getBoundingClientRect()
        setOpen({ panel, subject, threads: spot.threads.map(({ id }) => id), anchor: { left, top, bottom } })
      }}
    >
      <span aria-hidden="true">💬</span>
      {count}
    </button>
  )
}

export function LostThreads({
  panel,
  subject,
  lost,
  resolvedCount,
  strip,
}: {
  panel: string
  subject: string
  lost: readonly Thread[]
  resolvedCount: number
  strip: DOMRect | null
}) {
  const shown = useAtomValue(resolvedShownAtom(panel))
  const setShown = useAtomSet(resolvedShownAtom(panel))
  const setOpen = useAtomSet(openThreadsAtom)
  if (strip === null || (lost.length === 0 && resolvedCount === 0)) return null
  return createPortal(
    <section
      className="thread-lost"
      aria-label="Threads"
      style={{
        right: innerWidth - (strip.left + strip.width) + 8,
        top: strip.top + 6,
        maxWidth: Math.max(160, strip.width / 2),
      }}
    >
      {lost.map((thread) => (
        <button
          key={thread.id}
          type="button"
          className="thread-lost-row"
          onClick={(event) => {
            const { left, top, bottom } = event.currentTarget.getBoundingClientRect()
            setOpen({ panel, subject, threads: [thread.id], anchor: { left, top, bottom } })
          }}
        >
          <span className="thread-lost-what">
            <span aria-hidden="true">💬</span> lost its place
          </span>
          <q>{thread.quote}</q>
        </button>
      ))}
      {resolvedCount > 0 && (
        <button type="button" className="thread-resolved-toggle" aria-pressed={shown} onClick={() => setShown(!shown)}>
          {shown ? "Hide resolved" : `Show resolved (${resolvedCount})`}
        </button>
      )}
    </section>,
    document.body,
  )
}

function PanelThreads({ panel, subject }: { panel: string; subject: string }) {
  const threads = useAtomValue(threadsOfAtom(subject))
  const resolved = useAtomValue(resolvedShownAtom(panel))
  const open = useAtomValue(openThreadsAtom)
  const editing = useAtomValue(editorTextAtom(panel))
  const opened = open?.panel === panel ? open.threads : []
  const measured = useMeasured(panel, threads, resolved, opened)
  const resolvedCount = threads.filter((thread) => thread.resolved).length
  const { inEditor } = measured
  const lost = inEditor ? placeThreads(editing?.text ?? "", threads, false).lost : measured.lost
  if (threads.length === 0) return null
  return (
    <>
      {!inEditor && measured.spots.map((spot) => <Count key={spot.key} spot={spot} panel={panel} subject={subject} />)}
      <LostThreads panel={panel} subject={subject} lost={lost} resolvedCount={resolvedCount} strip={measured.strip} />
    </>
  )
}

function ThreadCardBlocks({
  connection,
  subject,
  thread,
}: {
  connection: Connection
  subject: string
  thread: string
}) {
  const stream = subjectStream(subject)
  const watched = useHeld(useAtomValue(sectionContentAtom(stream, THREAD_CARD, JSON.stringify({ thread }))))
  const blocks = watched && "value" in watched ? watched.value : []
  return <KitBlocks connection={connection} stream={stream} pkg={PKG} blocks={blocks} className="thread-card-body" />
}

const CHIP_WORDS: Record<Chip, string> = { answering: "answering…", answered: "answered" }

function PanelThreadChip({ subject }: { subject: string }) {
  const chip = chipOf(useAtomValue(threadsOfAtom(subject)))
  if (chip === null) return null
  return (
    <span className={`thread-chip ${chip}`} role="status">
      <span aria-hidden="true">💬</span> {CHIP_WORDS[chip]}
      {chip === "answered" && <span aria-hidden="true"> ●</span>}
    </span>
  )
}

export function ThreadChip({ panel }: { panel: string }) {
  const subject = useAtomValue(panelSubjectsAtom).get(panel)
  return subject === undefined ? null : <PanelThreadChip subject={subject} />
}

function ThreadBox({ connection }: { connection: Connection }) {
  const open = useAtomValue(openThreadsAtom)
  const setOpen = useAtomSet(openThreadsAtom)
  const held = useAtomValue(threadsOfAtom(open?.subject ?? ""))
  const unseen =
    open === null
      ? ""
      : held
          .filter((thread) => thread.unread && open.threads.includes(thread.id))
          .map(({ id }) => id)
          .join()
  useEffect(() => {
    if (open === null || unseen === "") return
    for (const thread of unseen.split(","))
      requested({ connection, stream: subjectStream(open.subject) }, SEE_THREAD, JSON.stringify({ thread }))
  }, [connection, open, unseen])
  const box = useRef<HTMLDivElement>(null)
  const placed = useAnchored(box, open?.anchor ?? null)
  const close = () => setOpen(null)
  useAway(box, close, ".floating-menu, .thread-count, .thread-lost-row, .gutter-thread")
  useTakesFocus(box)
  if (open === null) return null
  const escaped = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return
    event.stopPropagation()
    close()
  }
  return createPortal(
    <div
      ref={box}
      className="thread-box"
      role="dialog"
      aria-label="Thread"
      style={{ ...placed, width: BOX_WIDTH }}
      onKeyDown={escaped}
    >
      {open.threads.map((thread) => (
        <ThreadCardBlocks key={thread} connection={connection} subject={open.subject} thread={thread} />
      ))}
    </div>,
    document.body,
  )
}

export function ThreadsHost({ connection }: { connection: Connection }) {
  const subjects = useAtomValue(panelSubjectsAtom)
  return (
    <>
      {[...subjects].map(([panel, subject]) => (
        <PanelThreads key={panel} panel={panel} subject={subject} />
      ))}
      <ThreadBox connection={connection} />
    </>
  )
}
