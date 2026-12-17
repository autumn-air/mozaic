import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { toJson } from "@mozaic/wit-json"
import { type ReactNode, useContext, useEffect, useEffectEvent, useRef, useState } from "react"
import type { Density } from "../generated/mozaic_terminal.ts"
import {
  type StreamDivider,
  type StreamEntry,
  type StreamItem,
  StreamLayout,
  type StreamSource,
} from "../generated/mozaic_ui.ts"
import {
  aboutAtom,
  PAGE_OF_ENTRIES,
  paletteAtom,
  searchAtom,
  searchHitsAtom,
  settingValuesAtom,
  streamItemsAtom,
  streamSourcesAtom,
} from "./atoms.ts"
import { ChatEntry } from "./ChatEntry.tsx"
import { away, type Chapter, chaptered, clockOf, summaryOf, titleOf } from "./chapters.ts"
import type { Connection } from "./connection.ts"
import { useDensity } from "./density.ts"
import { useDescribes } from "./described.ts"
import { CopyTitle, EntryMenu, type Point, selectedWithin, ToneChip, toneClass, useNow } from "./EntryParts.tsx"
import { useEntries } from "./entries.ts"
import { FromClaude } from "./FromClaude.tsx"
import { useFoldChoices } from "./foldChoices.ts"
import { useHeld } from "./held.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { TERMINAL } from "./kinds.ts"
import { Button } from "./kit/Button.tsx"
import { tip } from "./kit/tip.ts"
import { duration, placed, runStyle, stamped, tilde } from "./output.ts"
import { Problem } from "./Problem.tsx"
import { kept } from "./panelsKept.ts"
import { StopButton } from "./StopButton.tsx"
import { searched } from "./search.ts"
import { bareSelection, entrySelection } from "./selections.ts"
import { named } from "./settingRows.ts"
import { countdownChip, type FromSource, fromSource, merged, type Source, signClass } from "./stream.ts"
import { EntryThreads } from "./Threads.tsx"
import { TerminalTuned } from "./terminalTuning.ts"
import { inEditable } from "./textMenu.ts"
import { entrySubject } from "./threads.ts"

const AT_BOTTOM = 4
const NEAR_TOP = "400px"
const home = new URLSearchParams(location.search).get("home") ?? ""

type Watched = {
  readonly items: readonly StreamItem[]
  readonly unanswered: string | null
  readonly layout: StreamLayout
}

type WatchProps = {
  stream: string
  pkg: string
  source: StreamSource
  query: string
  count: number
  onItems: (watched: Watched) => void
}

function SourceWatch({ stream, pkg, source, query, count, onItems }: WatchProps) {
  const values = useAtomValue(settingValuesAtom(pkg))
  const layout = named(StreamLayout, values, source.layout, "cards")
  const asked = layout === "chat" && source.chatQuery !== null ? `${pkg}/${source.chatQuery}` : query
  const watched = useHeld(useAtomValue(streamItemsAtom(asked, stream, toJson({ count }))))
  const reported = useEffectEvent(onItems)
  useEffect(() => {
    if (watched === undefined) return
    reported(
      "value" in watched
        ? { items: watched.value, unanswered: null, layout }
        : { items: [], unanswered: watched.unanswered, layout },
    )
  }, [watched, layout])
  return null
}

const chapterKey = (key: string) => `chapter:${key}`

type EntriesProps = { stream: string; pkg: string; connection: Connection }

export function StreamEntries({ stream, pkg, connection }: EntriesProps) {
  const [count, setCount] = useState(PAGE_OF_ENTRIES)
  const [watched, setWatched] = useState<ReadonlyMap<string, Watched>>(new Map())
  const { keepOpen, chapters } = useContext(TerminalTuned)
  const query = useAtomValue(searchAtom(stream))
  const setHits = useAtomSet(searchHitsAtom(stream))
  const density = useDensity(stream)
  const sources = useAtomValue(streamSourcesAtom)
  const here = useAtomValue(aboutAtom).get(stream)?.cwd ?? null
  const folds = useFoldChoices(kept, stream)
  const top = useRef<HTMLDivElement>(null)

  const watching = sources.map(({ pkg, value }) => ({ pkg, value, key: `${pkg}/${value.query}` }))
  const fromSources: Source<FromSource>[] = watching.map(({ pkg, value, key }) => {
    const items = watched.get(key)?.items ?? []
    return {
      items: fromSource(pkg, value, items, watched.get(key)?.layout),
      full: items.filter((item) => item._tag === "entry").length >= count,
    }
  })
  const full = fromSources.some((source) => source.full)
  const rows = merged(fromSources)
  const problems = [...watched.values()].flatMap((each) => (each.unanswered === null ? [] : [each.unanswered]))

  const onNearTop = useEffectEvent(() => {
    if (full) setCount(count + PAGE_OF_ENTRIES)
  })

  const onScrolled = useEffectEvent((scroller: Element) => {
    if (scroller.scrollTop <= -AT_BOTTOM) return
    if (count > PAGE_OF_ENTRIES) setCount(PAGE_OF_ENTRIES)
  })

  useEffect(() => {
    const sentinel = top.current
    const scroller = sentinel?.closest(".stream")
    if (!sentinel || !scroller) return
    const observer = new IntersectionObserver(([entry]) => entry?.isIntersecting && onNearTop(), {
      root: scroller,
      rootMargin: `${NEAR_TOP} 0px 0px 0px`,
    })
    const onScroll = () => onScrolled(scroller)
    observer.observe(sentinel)
    scroller.addEventListener("scroll", onScroll)
    return () => {
      observer.disconnect()
      scroller.removeEventListener("scroll", onScroll)
    }
  }, [])

  const items = rows.flatMap((row) => (row._tag === "item" ? [row.item] : []))
  const lastRan = (items.findLast((item) => item.shown.pkg === pkg) ?? items.at(-1))?.shown
  useDescribes(stream, () =>
    lastRan === undefined
      ? bareSelection(stream, pkg)
      : entrySelection(stream, lastRan.pkg, lastRan.entry.id, lastRan.entry.title),
  )
  const keptOpen = (chat: boolean) =>
    items
      .filter((item) => (item.shown.layout === "chat") === chat && item.shown.entry.body.length > 0)
      .slice(keepOpen === 0 ? items.length : -keepOpen)
      .map((item) => item.key)
  const opened = new Set([...keptOpen(false), ...keptOpen(true)])
  const hitOf = ({ entry }: FromSource) => searched(query, [entry.title, entry.folder ?? ""])
  const hits = items.filter((item) => hitOf(item.shown) === true).length

  const total = items.length
  useEffect(() => setHits({ found: hits, of: total }), [hits, total, setHits])

  const viewOf = (key: string, shown: FromSource) => {
    const hit = hitOf(shown)
    const chat = shown.layout === "chat" && density !== "raw"
    const marked = (view: ReactNode) => (
      <div key={key} className={hit === false ? "search-dim" : undefined} data-hit-of={hit ? stream : undefined}>
        {view}
      </div>
    )
    const { opens } = shown.entry
    const open =
      density === "raw" || opens === "held" || (folds.chosen(key) ?? (opens === "atFirst" || opened.has(key)))
    const onToggle = () => folds.choose(key, !open)
    if (chat)
      return marked(
        <ChatEntry
          connection={connection}
          stream={stream}
          pkg={shown.pkg}
          entry={shown.entry}
          open={open}
          onToggle={onToggle}
        />,
      )
    return marked(
      <EntryView
        connection={connection}
        stream={stream}
        pkg={shown.pkg}
        entry={shown.entry}
        open={open}
        density={density}
        here={here}
        onToggle={onToggle}
      />,
    )
  }

  const dividerOf = (key: string, { label, tone, hover }: StreamDivider, at: number) => (
    <p key={key} className={tone === null ? "divider" : `divider tone-${tone}`} {...tip(hover ?? undefined)}>
      {label} · {stamped(at, new Date())}
    </p>
  )

  const grouped = density === "detailed" && chapters.show ? chaptered(rows, chapters.breakAfter * 1000, home) : null
  const latest = grouped?.findLast((group) => group._tag === "chapter")?.key
  const views =
    grouped === null
      ? rows.map((row) =>
          row._tag === "divider" ? dividerOf(row.key, row.divider, row.at) : viewOf(row.item.key, row.item.shown),
        )
      : grouped.map((group) => {
          if (group._tag === "divider") return dividerOf(group.key, group.divider, group.at)
          if (group._tag === "item") return viewOf(group.item.key, group.item.shown)
          const groupHits = group.items.map((item) => hitOf(item.shown))
          if (groupHits.every((hit) => hit === false)) return null
          const open =
            groupHits.some((hit) => hit === true) ||
            (folds.chosen(chapterKey(group.key)) ?? (chapters.open === "all" || group.key === latest))
          return (
            <ChapterView
              key={`chapter-${group.key}`}
              chapter={group}
              open={open}
              onToggle={() => folds.choose(chapterKey(group.key), !open)}
            >
              {group.items.map((item) => viewOf(item.key, item.shown))}
            </ChapterView>
          )
        })

  return (
    <section className={`blocks dens-${density}`} aria-label="What happened in this terminal">
      {watching.map(({ key, pkg, value }) => (
        <SourceWatch
          key={key}
          stream={stream}
          pkg={pkg}
          source={value}
          query={key}
          count={count}
          onItems={(next) => setWatched((now) => new Map(now).set(key, next))}
        />
      ))}
      <div ref={top} className="sentinel" />
      {problems.map((problem) => (
        <Problem key={problem} text={`Part of this stream is unavailable: ${problem}`} />
      ))}
      {views}
    </section>
  )
}

type ChapterProps = { chapter: Chapter<FromSource>; open: boolean; onToggle: () => void; children: ReactNode }

function ChapterView({ chapter, open, onToggle, children }: ChapterProps) {
  const title = titleOf(chapter)
  return (
    <>
      {chapter.gap !== null && <p className="divider">stepped away · {away(chapter.gap)}</p>}
      <section className={`chapter${open ? " open" : ""}`} aria-label={title}>
        <button
          type="button"
          className="chapter-h"
          aria-expanded={open}
          {...tip(chapter.folder === null ? undefined : tilde(chapter.folder, home))}
          onClick={onToggle}
        >
          <span className="chapter-caret" aria-hidden="true" />
          <b className="chapter-title">{title}</b>
          <span className="chapter-sum">{summaryOf(chapter, clockOf)}</span>
        </button>
        {open && <div className="chapter-b">{children}</div>}
      </section>
    </>
  )
}

type EntryProps = {
  connection: Connection
  stream: string
  pkg: string
  entry: StreamEntry
  open: boolean
  density: Density
  here: string | null
  onToggle: () => void
}

const TICK_MS = 1000
const useElapsed = (startedAt: number, running: boolean) => {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    if (!running) return
    const ticking = setInterval(() => setNow(Date.now()), TICK_MS)
    return () => clearInterval(ticking)
  }, [running])
  return Math.max(0, now - startedAt)
}

function EntryView({ connection, stream, pkg, entry, open, density, here, onToggle }: EntryProps) {
  const palette = useAtomValue(paletteAtom)
  const [problem, setProblem] = useState<string>()
  const [menuAt, setMenuAt] = useState<Point>()
  const { run } = useEntries({ connection, stream, pkg, onProblem: setProblem, onAsk: () => {} })
  const empty = entry.body.length === 0
  const signed = entry.sign !== null
  const folder = entry.folder === null ? null : tilde(entry.folder, home)
  const elapsed = useElapsed(Number(entry.startedAt), entry.durationMs === null)
  const countsTo = entry.countsTo === null ? null : Number(entry.countsTo)
  const now = useNow(countsTo !== null)
  const chip = countsTo === null ? entry.chip : countdownChip(countsTo, now)
  const took = entry.note ?? duration(entry.durationMs === null ? elapsed : Number(entry.durationMs))
  const title = signed ? (
    <span className="prompt">{entry.title}</span>
  ) : (
    <code className="command">
      {entry.styledTitle === null
        ? entry.title
        : placed(entry.styledTitle).map((part) => (
            <span key={part.column} style={runStyle(palette, part)}>
              {part.text}
            </span>
          ))}
    </code>
  )
  const shape = empty ? " empty" : open ? "" : " collapsed"
  const holder = useRef<HTMLElement>(null)
  const threadKey = entrySubject(pkg, stream, entry.id)
  return (
    <>
      <article
        className={`block ${toneClass(entry.tone)}${signed ? " signed" : ""}${shape}`}
        data-about={pkg}
        data-thread={threadKey}
        data-entry={entry.id}
        data-entry-title={entry.title}
        ref={holder}
        onContextMenu={(event) => {
          if (event.defaultPrevented || inEditable(event.target) || selectedWithin(event.currentTarget)) return
          event.preventDefault()
          setMenuAt({ x: event.clientX, y: event.clientY })
        }}
      >
        <div className="block-header">
          <span className="caret" aria-hidden="true" />
          <span className="heading">
            <span className="command-line">
              {density === "raw" && folder !== null && <span className="raw-prefix">{folder} ❯</span>}
              {signed && <span className={signClass(entry.sign)}>{entry.sign}</span>}
              {empty ? (
                title
              ) : (
                <button
                  type="button"
                  className="block-toggle"
                  aria-expanded={open}
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={onToggle}
                >
                  {title}
                </button>
              )}
              <CopyTitle title={entry.title} />
            </span>
            {density !== "raw" && (
              <span className="meta">
                {folder !== null && (density === "detailed" || entry.folder !== here) && `${folder} · `}
                {took}
                {entry.about.map((said) => (
                  <span key={said} className="context-note">
                    {" "}
                    · {said}
                  </span>
                ))}
              </span>
            )}
          </span>
          {entry.stop && (
            <StopButton
              connection={connection}
              stream={stream}
              request={`${pkg}/${entry.stop.request}`}
              payload={entry.stop.payload}
            />
          )}
          {entry.buttons.map((button) => (
            <Button key={button.label} size="small" onClick={() => run(button)}>
              {button.label}
            </Button>
          ))}
          {pkg === TERMINAL && (
            <FromClaude connection={connection} stream={stream} block={entry.id} onProblem={setProblem} />
          )}
          <EntryMenu
            connection={connection}
            stream={stream}
            pkg={pkg}
            entry={entry}
            at={menuAt}
            onOpen={setMenuAt}
            onClose={() => setMenuAt(undefined)}
            onProblem={setProblem}
          />
          <ToneChip chip={chip} tone={entry.tone} counting={countsTo !== null} />
        </div>
        {problem && <Problem text={problem} />}
        {open && !empty && (
          <KitBlocks connection={connection} stream={stream} pkg={pkg} blocks={entry.body} className="entry-body" />
        )}
      </article>
      {open && !empty && <EntryThreads connection={connection} panel={stream} subject={threadKey} holder={holder} />}
    </>
  )
}
