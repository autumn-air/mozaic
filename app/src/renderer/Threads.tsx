import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { type KeyboardEvent, type RefObject, useCallback, useEffect, useEffectEvent, useRef, useState } from "react"
import { createPortal } from "react-dom"
import type { Thread } from "../generated/mozaic_threads.ts"
import type { ThreadBlockSlot } from "./atoms.ts"
import {
  editorTextAtom,
  lostThreadsAtom,
  type OpenThreads,
  openThreadsAtom,
  panelSubjectsAtom,
  resolvedShownAtom,
  sectionContentAtom,
  threadBlocksAtom,
  threadsOfAtom,
} from "./atoms.ts"
import { pageThreads } from "./bridge.ts"
import type { Connection } from "./connection.ts"
import { useTakesFocus } from "./focus.ts"
import { useHeld } from "./held.ts"
import { SEE_THREAD, THREAD_CARD } from "./hosts.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { requested } from "./requests.ts"
import { ThreadsButton } from "./ThreadList.tsx"
import {
  blockOf,
  blockSpans,
  countOf,
  dropSlots,
  groupedByWords,
  type HostBox,
  inHost,
  placeThreads,
  scaleOf,
  slotAfter,
  subjectStream,
  textMap,
} from "./threads.ts"
import { viewInside } from "./webPark.ts"

const PKG = "mozaic:threads"
const TINT = "thread-tint"
const OPEN_TINT = "thread-open"
const STRIP_GAP = 6
const MIN_STRIP = 160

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

type Strip = {
  readonly right: number
  readonly top: number
  readonly maxWidth: number
  readonly width: number
  readonly maxHeight: number
}

type Spot = {
  readonly key: string
  readonly threads: readonly Thread[]
  readonly left: number
  readonly top: number
}

type Measured = {
  readonly spots: readonly Spot[]
  readonly lost: readonly Thread[]
  readonly overlay: HTMLElement | null
  readonly strip: Strip | null
  readonly inEditor: boolean
  readonly view: HTMLElement | null
  readonly inline: readonly ThreadBlockSlot[]
}

type Rooted = () => Element | undefined

const NOTHING: Measured = { spots: [], lost: [], overlay: null, strip: null, inEditor: false, view: null, inline: [] }

const overlayOf = (host: HTMLElement, below: number) => {
  const found = host.querySelector<HTMLElement>(":scope > .thread-overlay")
  const overlay = found ?? host.appendChild(document.createElement("div"))
  if (found === null) {
    overlay.className = "thread-overlay"
    overlay.setAttribute("data-threads-skip", "")
  }
  if (getComputedStyle(host).position === "static") host.style.position = "relative"
  overlay.style.top = `${below}px`
  return overlay
}

const hostBox = (host: HTMLElement): HostBox => {
  const { left, top, width } = host.getBoundingClientRect()
  return {
    rect: { left, top, width },
    layoutWidth: host.offsetWidth,
    border: { left: host.clientLeft, top: host.clientTop },
  }
}

const measure = (
  tintKey: string,
  rooted: Rooted,
  threads: readonly Thread[],
  resolved: boolean,
  open: readonly string[],
): Measured => {
  const frame = rooted()
  const host = frame?.closest<HTMLElement>("[data-panel]") ?? null
  if (frame === undefined || host === null) {
    retinted(tintKey, [], [])
    return NOTHING
  }
  const inEditor = frame.querySelector(".cm-editor") !== null
  const header = frame.querySelector(":scope > header")?.getBoundingClientRect()
  const bounds = frame.getBoundingClientRect()
  const top = header?.bottom ?? bounds.top
  const box = hostBox(host)
  const below = header ? inHost({ left: 0, top: header.bottom }, box).top : 0
  const overlay = overlayOf(host, below)
  const scale = scaleOf(box)
  const corner = inHost({ left: bounds.left, top }, box, below)
  const strip = {
    right: host.clientWidth - corner.left - bounds.width / scale + STRIP_GAP,
    top: corner.top + STRIP_GAP,
    maxWidth: Math.max(MIN_STRIP, bounds.width / scale / 2),
    width: Math.max(MIN_STRIP, bounds.width / scale - 2 * STRIP_GAP),
    maxHeight: Math.max(MIN_STRIP, bounds.height / scale - 2 * STRIP_GAP),
  }
  const view = (frame.querySelector(".web-frame") === null ? undefined : viewInside(frame)) ?? null
  if (view !== null) {
    dropSlots(frame, new Set())
    retinted(tintKey, [], [])
    return { ...NOTHING, overlay, strip, view }
  }
  const map = textMap(frame)
  const body = frame.querySelector(".entry-body")
  const after = (body && map.startOf(body)) || 0
  const spans = inEditor ? [] : blockSpans(frame, map)
  const { placed, lost } = placeThreads(
    inEditor ? "" : map.text,
    threads,
    resolved,
    after,
    spans.length === 0 ? undefined : spans,
  )
  const tint: Range[] = []
  const tintOpen: Range[] = []
  const inline: ThreadBlockSlot[] = []
  const spots = groupedByWords(placed).flatMap(({ key, found }) => {
    const [first] = found
    const range = first === undefined ? null : map.range(first.from, first.to)
    if (first === undefined || range === null) return []
    const own = found.map((each) => each.thread)
    const isOpen = own.some((thread) => open.includes(thread.id))
    ;(isOpen ? tintOpen : tint).push(range)
    if (isOpen && !inEditor)
      inline.push({
        element: slotAfter(blockOf(range.endContainer), frame),
        threads: own.map(({ id }) => id),
        changed: found.some((each) => each.changed === true),
      })
    const rects = [...range.getClientRects()]
    const end = rects[rects.length - 1]
    if (end === undefined || end.bottom < top || end.top > bounds.bottom) return []
    return [{ key, threads: own, ...inHost({ left: end.right, top: end.top }, box, below) }]
  })
  dropSlots(frame, new Set(inline.map(({ element }) => element)))
  retinted(tintKey, tint, tintOpen)
  return { spots, lost, overlay, strip, inEditor, view: null, inline }
}

const useMeasured = (
  tintKey: string,
  rooted: Rooted,
  threads: readonly Thread[],
  resolved: boolean,
  open: readonly string[],
) => {
  const [measured, setMeasured] = useState<Measured>(NOTHING)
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
    const changes = new MutationObserver((records) => {
      if (records.some(({ target }) => !(target as Node).parentElement?.closest(".thread-overlay, .thread-slot")))
        schedule()
    })
    const resizes = new ResizeObserver(schedule)
    const watched = root()?.closest("[data-panel]") ?? root()
    if (watched) {
      changes.observe(watched, { childList: true, subtree: true, characterData: true })
      resizes.observe(watched)
    }
    addEventListener("scroll", schedule, true)
    addEventListener("resize", schedule)
    return () => {
      cancelAnimationFrame(frame)
      changes.disconnect()
      resizes.disconnect()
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

const opened = (
  setOpen: (open: OpenThreads | null | ((held: OpenThreads | null) => OpenThreads | null)) => void,
  panel: string,
  subject: string,
  threads: readonly Thread[],
  element: HTMLElement,
) => {
  const ids = threads.map(({ id }) => id)
  const { left, top, bottom } = element.getBoundingClientRect()
  setOpen((held) =>
    held?.panel === panel && held.threads.join() === ids.join()
      ? null
      : { panel, subject, threads: ids, anchor: { left, top, bottom } },
  )
}

function Count({ spot, panel, subject }: { spot: Spot; panel: string; subject: string }) {
  const setOpen = useAtomSet(openThreadsAtom)
  const count = countOf(spot.threads)
  return (
    <button
      type="button"
      className="thread-count"
      aria-label={`Open thread · ${label(count)}`}
      style={{ left: spot.left + 3, top: spot.top }}
      onClick={(event) => opened(setOpen, panel, subject, spot.threads, event.currentTarget)}
    >
      <span aria-hidden="true">💬</span>
      {count}
    </button>
  )
}

const closedHere = (panel: string) => (held: OpenThreads | null) => (held?.panel === panel ? null : held)

function ThreadInside({
  connection,
  panel,
  subject,
  threads,
  changed = false,
}: {
  connection: Connection
  panel: string
  subject: string
  threads: readonly string[]
  changed?: boolean
}) {
  const setOpen = useAtomSet(openThreadsAtom)
  const revealed = useAtomValue(openThreadsAtom)?.reveal === true
  const section = useRef<HTMLElement>(null)
  const scrolled = useEffectEvent(() => section.current?.scrollIntoView({ block: "nearest" }))
  useSeen(connection, subject, threads)
  useTakesFocus(section)
  useEffect(() => {
    if (revealed) scrolled()
  }, [revealed])
  return (
    <section
      ref={section}
      className="thread-inline"
      aria-label="Thread"
      onKeyDown={closedByEscape(() => setOpen(closedHere(panel)))}
    >
      <button
        type="button"
        className="thread-inline-close"
        aria-label="Close thread"
        onClick={() => setOpen(closedHere(panel))}
      >
        ×
      </button>
      {changed && <p className="thread-moved">The words this thread was on have changed.</p>}
      {threads.map((thread) => (
        <ThreadCardBlocks key={thread} connection={connection} subject={subject} thread={thread} />
      ))}
    </section>
  )
}

function OpenUnplaced({
  connection,
  panel,
  subject,
  ids,
  overlay,
  strip,
}: {
  connection: Connection
  panel: string
  subject: string
  ids: readonly string[]
  overlay: HTMLElement | null
  strip: Strip | null
}) {
  if (overlay === null || strip === null || ids.length === 0) return null
  return createPortal(
    <div
      className="thread-lost wide"
      style={{ right: strip.right, top: strip.top, width: strip.width, maxHeight: strip.maxHeight }}
    >
      <ThreadInside connection={connection} panel={panel} subject={subject} threads={ids} />
    </div>,
    overlay,
  )
}

const useLostMarks = (panel: string, mine: readonly Thread[], lost: readonly string[]) => {
  const setLost = useAtomSet(lostThreadsAtom(panel))
  const ids = mine.map(({ id }) => id).join()
  const marked = lost.join()
  useEffect(() => {
    const own = ids === "" ? [] : ids.split(",")
    const now = marked === "" ? [] : marked.split(",")
    setLost((held) => [...held.filter((id) => !own.includes(id)), ...now])
    return () => setLost((held) => held.filter((id) => !own.includes(id)))
  }, [setLost, ids, marked])
}

function WebThreads({
  connection,
  panel,
  subject,
  view,
  threads,
  overlay,
  strip,
}: {
  connection: Connection
  panel: string
  subject: string
  view: HTMLElement
  threads: readonly Thread[]
  overlay: HTMLElement | null
  strip: Strip | null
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
  const lost = visible.filter((thread, index) => found[index] !== true && !thread.resolved)
  useLostMarks(
    panel,
    threads,
    (found.length === 0 ? [] : lost).map(({ id }) => id),
  )
  const here = open?.panel === panel ? open.threads : []
  return (
    <OpenUnplaced
      connection={connection}
      panel={panel}
      subject={subject}
      ids={visible.filter(({ id }) => here.includes(id)).map(({ id }) => id)}
      overlay={overlay}
      strip={strip}
    />
  )
}

function InlineSlots({
  connection,
  panel,
  subject,
  slots,
}: {
  connection: Connection
  panel: string
  subject: string
  slots: readonly ThreadBlockSlot[]
}) {
  return slots.map((slot) =>
    createPortal(
      <ThreadInside
        connection={connection}
        panel={panel}
        subject={subject}
        threads={slot.threads}
        changed={slot.changed}
      />,
      slot.element,
      slot.threads.join(),
    ),
  )
}

function PanelThreads({ connection, panel, subject }: { connection: Connection; panel: string; subject: string }) {
  const threads = useAtomValue(threadsOfAtom(subject))
  const resolved = useAtomValue(resolvedShownAtom(panel))
  const open = useAtomValue(openThreadsAtom)
  const editing = useAtomValue(editorTextAtom(panel))
  const opened = open?.panel === panel ? open.threads : []
  const rooted = useCallback(() => frameOf(panel), [panel])
  const measured = useMeasured(panel, rooted, threads, resolved, opened)
  const { inEditor } = measured
  const lost = inEditor ? placeThreads(editing?.text ?? "", threads, false).lost : measured.lost
  useLostMarks(panel, threads, measured.view === null ? lost.map(({ id }) => id) : [])
  if (threads.length === 0) return null
  if (measured.view !== null)
    return (
      <WebThreads
        connection={connection}
        panel={panel}
        subject={subject}
        view={measured.view}
        threads={threads}
        overlay={measured.overlay}
        strip={measured.strip}
      />
    )
  return (
    <>
      {!inEditor &&
        measured.overlay !== null &&
        createPortal(
          measured.spots.map((spot) => <Count key={spot.key} spot={spot} panel={panel} subject={subject} />),
          measured.overlay,
        )}
      <InlineSlots connection={connection} panel={panel} subject={subject} slots={measured.inline} />
      <OpenUnplaced
        connection={connection}
        panel={panel}
        subject={subject}
        ids={lost.filter(({ id }) => opened.includes(id)).map(({ id }) => id)}
        overlay={measured.overlay}
        strip={measured.strip}
      />
    </>
  )
}

export function EntryThreads({
  connection,
  panel,
  subject,
  holder,
}: {
  connection: Connection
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
  useLostMarks(
    panel,
    threads,
    measured.lost.map(({ id }) => id),
  )
  if (threads.length === 0 || measured.overlay === null) return null
  return (
    <>
      <InlineSlots connection={connection} panel={panel} subject={subject} slots={measured.inline} />
      {createPortal(
        <>
          {measured.spots.map((spot) => (
            <Count key={spot.key} spot={spot} panel={panel} subject={subject} />
          ))}
          <OpenUnplaced
            connection={connection}
            panel={panel}
            subject={subject}
            ids={measured.lost.filter(({ id }) => opened.includes(id)).map(({ id }) => id)}
            overlay={measured.overlay}
            strip={measured.strip}
          />
        </>,
        measured.overlay,
      )}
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

const closedByEscape = (close: () => void) => (event: KeyboardEvent) => {
  if (event.key !== "Escape") return
  event.stopPropagation()
  close()
}

export function ThreadChip({ panel }: { panel: string }) {
  return <ThreadsButton panel={panel} />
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

function EditorThread({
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
  return createPortal(
    <ThreadInside connection={connection} panel={panel} subject={subject} threads={slot.threads} />,
    slot.element,
  )
}

function EditorThreads({ connection, panel, subject }: { connection: Connection; panel: string; subject: string }) {
  const slots = useAtomValue(threadBlocksAtom(panel))
  return slots.map((slot) => (
    <EditorThread key={slot.threads.join()} connection={connection} panel={panel} subject={subject} slot={slot} />
  ))
}

export function ThreadsHost({ connection }: { connection: Connection }) {
  const subjects = useAtomValue(panelSubjectsAtom)
  return (
    <>
      {[...subjects].map(([panel, subject]) => (
        <PanelThreads key={panel} connection={connection} panel={panel} subject={subject} />
      ))}
      {[...subjects].map(([panel, subject]) => (
        <EditorThreads key={panel} connection={connection} panel={panel} subject={subject} />
      ))}
    </>
  )
}
