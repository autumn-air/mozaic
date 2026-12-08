import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { type KeyboardEvent, type RefObject, useCallback, useEffect, useEffectEvent, useRef, useState } from "react"
import { createPortal } from "react-dom"
import type { Thread } from "../generated/mozaic_threads.ts"
import type { ThreadBlockSlot } from "./atoms.ts"
import {
  editorTextAtom,
  openThreadsAtom,
  panelSubjectsAtom,
  resolvedShownAtom,
  sectionContentAtom,
  threadBlocksAtom,
  threadsOfAtom,
} from "./atoms.ts"
import { useAway } from "./away.ts"
import { pageThreads } from "./bridge.ts"
import type { Connection } from "./connection.ts"
import { useAnchored } from "./fitted.ts"
import { useTakesFocus } from "./focus.ts"
import { useHeld } from "./held.ts"
import { SEE_THREAD, THREAD_CARD } from "./hosts.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { requested } from "./requests.ts"
import { type Chip, chipOf, countOf, groupedByWords, placeThreads, subjectStream, textMap } from "./threads.ts"
import { viewInside } from "./webPark.ts"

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
  readonly view: HTMLElement | null
}

type Rooted = () => Element | undefined

const measure = (
  tintKey: string,
  rooted: Rooted,
  threads: readonly Thread[],
  resolved: boolean,
  open: readonly string[],
): Measured => {
  const frame = rooted()
  if (frame === undefined) {
    retinted(tintKey, [], [])
    return { spots: [], lost: [], strip: null, inEditor: false, view: null }
  }
  const inEditor = frame.querySelector(".cm-editor") !== null
  const header = frame.querySelector(":scope > header")?.getBoundingClientRect()
  const bounds = frame.getBoundingClientRect()
  const top = header?.bottom ?? bounds.top
  const view = (frame.querySelector(".web-frame") === null ? undefined : viewInside(frame)) ?? null
  if (view !== null) {
    retinted(tintKey, [], [])
    return { spots: [], lost: [], strip: new DOMRect(bounds.left, top, bounds.width, 0), inEditor: false, view }
  }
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
  retinted(tintKey, tint, tintOpen)
  return { spots, lost, strip: new DOMRect(bounds.left, top, bounds.width, 0), inEditor, view: null }
}

const useMeasured = (
  tintKey: string,
  rooted: Rooted,
  threads: readonly Thread[],
  resolved: boolean,
  open: readonly string[],
) => {
  const [measured, setMeasured] = useState<Measured>({ spots: [], lost: [], strip: null, inEditor: false, view: null })
  const opened = open.join()
  const redo = useEffectEvent(() => setMeasured(measure(tintKey, rooted, threads, resolved, open)))
  const root = useEffectEvent(rooted)

  const active = threads.length > 0

  useEffect(() => {
    if (!active) return
    let frame = 0
    const schedule = () => {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(redo)
    }
    const changes = new MutationObserver(schedule)
    const watched = root()?.closest("[data-panel]") ?? root()
    if (watched) changes.observe(watched, { childList: true, subtree: true, characterData: true })
    addEventListener("scroll", schedule, true)
    addEventListener("resize", schedule)
    return () => {
      cancelAnimationFrame(frame)
      changes.disconnect()
      removeEventListener("scroll", schedule, true)
      removeEventListener("resize", schedule)
      retinted(tintKey, [], [])
    }
  }, [tintKey, active])

  useEffect(() => {
    const frame = requestAnimationFrame(() =>
      setMeasured(measure(tintKey, rooted, threads, resolved, opened === "" ? [] : opened.split(","))),
    )
    return () => cancelAnimationFrame(frame)
  }, [tintKey, rooted, threads, resolved, opened])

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
  listed = [],
  resolvedCount,
  strip,
}: {
  panel: string
  subject: string
  lost: readonly Thread[]
  listed?: readonly Thread[]
  resolvedCount: number
  strip: DOMRect | null
}) {
  const shown = useAtomValue(resolvedShownAtom(panel))
  const setShown = useAtomSet(resolvedShownAtom(panel))
  const setOpen = useAtomSet(openThreadsAtom)
  if (strip === null || (lost.length === 0 && listed.length === 0 && resolvedCount === 0)) return null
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
      {listed.map((thread) => (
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
            <span aria-hidden="true">💬</span> {label(countOf([thread]))}
          </span>
          <q>{thread.quote}</q>
        </button>
      ))}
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

function WebThreads({
  panel,
  subject,
  view,
  threads,
  strip,
}: {
  panel: string
  subject: string
  view: HTMLElement
  threads: readonly Thread[]
  strip: DOMRect | null
}) {
  const shown = useAtomValue(resolvedShownAtom(panel))
  const open = useAtomValue(openThreadsAtom)
  const [found, setFound] = useState<readonly boolean[]>([])
  const visible = threads.filter((thread) => shown || !thread.resolved)
  const opened = visible.flatMap(({ id }, index) =>
    open?.panel === panel && open.threads.includes(id) ? [String(index)] : [],
  )
  const asked = JSON.stringify(visible.map(({ quote }) => quote))
  const lit = opened.join()
  useEffect(() => {
    const tint = () => {
      try {
        const id = (view as unknown as { getWebContentsId: () => number }).getWebContentsId()
        pageThreads(id, JSON.parse(asked) as string[], lit === "" ? [] : lit.split(",")).then(setFound, () =>
          setFound([]),
        )
      } catch {
        setFound([])
      }
    }
    tint()
    view.addEventListener("did-finish-load", tint)
    view.addEventListener("did-navigate-in-page", tint)
    const timer = setInterval(tint, 3000)
    return () => {
      view.removeEventListener("did-finish-load", tint)
      view.removeEventListener("did-navigate-in-page", tint)
      clearInterval(timer)
    }
  }, [view, asked, lit])
  const placed = visible.filter((_, index) => found[index] === true)
  const lost = visible.filter((thread, index) => found[index] !== true && !thread.resolved)
  const resolvedCount = threads.filter((thread) => thread.resolved).length
  return (
    <LostThreads
      panel={panel}
      subject={subject}
      lost={found.length === 0 ? [] : lost}
      listed={placed}
      resolvedCount={resolvedCount}
      strip={strip}
    />
  )
}

function PanelThreads({ panel, subject }: { panel: string; subject: string }) {
  const threads = useAtomValue(threadsOfAtom(subject))
  const resolved = useAtomValue(resolvedShownAtom(panel))
  const open = useAtomValue(openThreadsAtom)
  const editing = useAtomValue(editorTextAtom(panel))
  const opened = open?.panel === panel ? open.threads : []
  const rooted = useCallback(() => frameOf(panel), [panel])
  const measured = useMeasured(panel, rooted, threads, resolved, opened)
  const resolvedCount = threads.filter((thread) => thread.resolved).length
  const { inEditor } = measured
  const lost = inEditor ? placeThreads(editing?.text ?? "", threads, false).lost : measured.lost
  if (threads.length === 0) return null
  if (measured.view !== null)
    return <WebThreads panel={panel} subject={subject} view={measured.view} threads={threads} strip={measured.strip} />
  return (
    <>
      {!inEditor && measured.spots.map((spot) => <Count key={spot.key} spot={spot} panel={panel} subject={subject} />)}
      <LostThreads panel={panel} subject={subject} lost={lost} resolvedCount={resolvedCount} strip={measured.strip} />
    </>
  )
}

export function EntryThreads({
  panel,
  subject,
  holder,
}: {
  panel: string
  subject: string
  holder: RefObject<HTMLElement | null>
}) {
  const threads = useAtomValue(threadsOfAtom(subject))
  const resolved = useAtomValue(resolvedShownAtom(panel))
  const open = useAtomValue(openThreadsAtom)
  const opened = open?.panel === panel ? open.threads : []
  const rooted = useCallback(() => holder.current ?? undefined, [holder])
  const measured = useMeasured(subject, rooted, threads, resolved, opened)
  const resolvedCount = threads.filter((thread) => thread.resolved).length
  if (threads.length === 0) return null
  return createPortal(
    <>
      {measured.spots.map((spot) => (
        <Count key={spot.key} spot={spot} panel={panel} subject={subject} />
      ))}
      <LostThreads
        panel={panel}
        subject={subject}
        lost={measured.lost}
        resolvedCount={resolvedCount}
        strip={measured.strip}
      />
    </>,
    document.body,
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

const closedByEscape = (close: () => void) => (event: KeyboardEvent) => {
  if (event.key !== "Escape") return
  event.stopPropagation()
  close()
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

const useSeen = (connection: Connection, subject: string, ids: readonly string[]) => {
  const held = useAtomValue(threadsOfAtom(subject))
  const unseen = held
    .filter((thread) => thread.unread && ids.includes(thread.id))
    .map(({ id }) => id)
    .join()
  useEffect(() => {
    if (unseen === "") return
    for (const thread of unseen.split(","))
      requested({ connection, stream: subjectStream(subject) }, SEE_THREAD, JSON.stringify({ thread }))
  }, [connection, subject, unseen])
}

function ThreadBox({ connection }: { connection: Connection }) {
  const open = useAtomValue(openThreadsAtom)
  const setOpen = useAtomSet(openThreadsAtom)
  useSeen(connection, open?.subject ?? "", open?.threads ?? [])
  const box = useRef<HTMLDivElement>(null)
  const placed = useAnchored(box, open?.anchor ?? null)
  const close = () => setOpen((held) => (held?.inline === true ? held : null))
  useAway(box, close, ".floating-menu, .thread-count, .thread-lost-row, .gutter-thread")
  useTakesFocus(box)
  if (open === null || open.inline === true) return null
  return createPortal(
    <div
      ref={box}
      className="thread-box"
      role="dialog"
      aria-label="Thread"
      style={{ ...placed, width: BOX_WIDTH }}
      onKeyDown={closedByEscape(close)}
    >
      {open.threads.map((thread) => (
        <ThreadCardBlocks key={thread} connection={connection} subject={open.subject} thread={thread} />
      ))}
    </div>,
    document.body,
  )
}

function InlineThread({
  connection,
  panel,
  subject,
  slot,
}: {
  connection: Connection
  panel: string
  subject: string
  slot: ThreadBlockSlot
}) {
  const setOpen = useAtomSet(openThreadsAtom)
  const section = useRef<HTMLElement>(null)
  useSeen(connection, subject, slot.threads)
  useTakesFocus(section)
  return createPortal(
    <section
      ref={section}
      className="thread-inline"
      aria-label="Thread"
      onKeyDown={closedByEscape(() => setOpen((held) => (held?.panel === panel ? null : held)))}
    >
      <button
        type="button"
        className="thread-inline-close"
        aria-label="Close thread"
        onClick={() => setOpen((held) => (held?.panel === panel ? null : held))}
      >
        ×
      </button>
      {slot.threads.map((thread) => (
        <ThreadCardBlocks key={thread} connection={connection} subject={subject} thread={thread} />
      ))}
    </section>,
    slot.element,
  )
}

function InlineThreads({ connection, panel, subject }: { connection: Connection; panel: string; subject: string }) {
  const slots = useAtomValue(threadBlocksAtom(panel))
  return slots.map((slot) => (
    <InlineThread key={slot.threads.join()} connection={connection} panel={panel} subject={subject} slot={slot} />
  ))
}

export function ThreadsHost({ connection }: { connection: Connection }) {
  const subjects = useAtomValue(panelSubjectsAtom)
  return (
    <>
      {[...subjects].map(([panel, subject]) => (
        <PanelThreads key={panel} panel={panel} subject={subject} />
      ))}
      {[...subjects].map(([panel, subject]) => (
        <InlineThreads key={panel} connection={connection} panel={panel} subject={subject} />
      ))}
      <ThreadBox connection={connection} />
    </>
  )
}
