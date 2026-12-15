import { type KeyboardEvent, useEffect, useRef, useState } from "react"
import type { ActivityLog, ActivityShows } from "../generated/mozaic_ui.ts"
import type { ActivityRecord } from "../generated/mozaic_window.ts"
import {
  answerTo,
  appended,
  causeOf,
  dateOf,
  FIRST,
  type Kept,
  matches,
  payloadOf,
  summaryOf,
  TONES,
  timeOf,
  titleOf,
  whoOf,
} from "./activity.ts"
import type { Connection } from "./connection.ts"
import { Button } from "./kit/Button.tsx"
import { More, useRows } from "./More.tsx"
import { Problem } from "./Problem.tsx"
import { lastRows } from "./windowing.ts"

const PINNED_WITHIN = 4

const EMPTY: Record<ActivityShows, string> = {
  records: "Nothing yet. What it does shows here as it happens.",
  log: "It hasn't printed anything yet.",
}

type Props = { connection: Connection; activity: ActivityLog }

export function ActivityView({ connection, activity: { pkg, shows } }: Props) {
  const [kept, setKept] = useState<readonly Kept[]>([])
  const [loaded, setLoaded] = useState(false)
  const [problem, setProblem] = useState<string>()
  const [filter, setFilter] = useState("")
  const [open, setOpen] = useState<string>()
  const [behind, setBehind] = useState(false)
  const scroller = useRef<HTMLDivElement>(null)
  const content = useRef<HTMLOListElement>(null)
  const pinned = useRef(true)
  const grew = useRef(false)

  useEffect(
    () =>
      connection.followActivity(
        { pkg, shows, count: FIRST },
        (items) => {
          setLoaded(true)
          setKept((before) => appended(before, items))
        },
        setProblem,
      ),
    [connection, pkg, shows],
  )

  useEffect(() => {
    const view = scroller.current
    if (!view || !content.current) return
    const onScroll = () => {
      pinned.current = view.scrollHeight - view.scrollTop - view.clientHeight < PINNED_WITHIN
      if (pinned.current) setBehind(false)
    }
    const observer = new ResizeObserver(() => {
      if (grew.current) {
        grew.current = false
        return
      }
      if (pinned.current) view.scrollTop = view.scrollHeight
      else setBehind(true)
    })
    view.addEventListener("scroll", onScroll)
    observer.observe(content.current)
    return () => {
      view.removeEventListener("scroll", onScroll)
      observer.disconnect()
    }
  }, [])

  useEffect(() => {
    if (open === undefined) return
    scroller.current?.querySelector(`[data-event="${CSS.escape(open)}"]`)?.scrollIntoView({ block: "nearest" })
  }, [open])

  const latest = () => {
    pinned.current = true
    setBehind(false)
    if (scroller.current) scroller.current.scrollTop = scroller.current.scrollHeight
  }

  const keyed = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key !== "Escape" || filter === "") return
    event.preventDefault()
    event.stopPropagation()
    setFilter("")
  }

  const matching = kept.filter(({ item }) => matches(item, filter))
  const paged = useRows(matching.length, filter)
  const shown = lastRows(matching, paged.shown)
  const growing = () => {
    grew.current = true
    paged.grow()
  }
  const what = shows === "log" ? "log" : "activity"
  return (
    <div className="activity">
      <search className="activity-bar">
        <input
          type="text"
          className="activity-filter"
          aria-label={`Filter its ${what}`}
          placeholder="Filter"
          spellCheck={false}
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
          onKeyDown={keyed}
        />
        <span className="activity-count" aria-live="polite">
          {filter === "" ? kept.length : `${matching.length} of ${kept.length}`}
        </span>
      </search>
      <div ref={scroller} className="activity-scroll">
        <More hidden={paged.hidden} onMore={growing} />
        <ol ref={content} className={`activity-list ${shows}`} aria-label={`Its ${what}`}>
          {shown.map(({ key, item }) =>
            item._tag === "line" ? (
              <li key={key} className="activity-line">
                {item.value}
              </li>
            ) : (
              <RecordRow key={key} record={item} pkg={pkg} kept={kept} open={open === item.event} onOpen={setOpen} />
            ),
          )}
        </ol>
      </div>
      {loaded && kept.length === 0 && <p className="hint">{EMPTY[shows]}</p>}
      {kept.length > 0 && matching.length === 0 && <p className="hint">Nothing matches “{filter}”.</p>}
      {behind && (
        <Button size="small" className="activity-latest" onClick={latest}>
          Show the latest
        </Button>
      )}
      {problem && <Problem text={problem} />}
    </div>
  )
}

type RowProps = {
  record: ActivityRecord
  pkg: string
  kept: readonly Kept[]
  open: boolean
  onOpen: (event: string | undefined) => void
}

function RecordRow({ record, pkg, kept, open, onOpen }: RowProps) {
  const who = whoOf(record, pkg)
  return (
    <li className="activity-record" data-event={record.event}>
      <button
        type="button"
        className="activity-head"
        aria-expanded={open}
        onClick={() => onOpen(open ? undefined : record.event)}
      >
        <time className="activity-time" dateTime={new Date(Number(record.ts)).toISOString()}>
          {timeOf(record.ts)}
        </time>
        <span className={`activity-kind ${TONES[record.kind]}`}>{record.kind}</span>
        <span className="activity-title">{titleOf(record, pkg)}</span>
        {who && <span className="activity-who">{who}</span>}
        <span className="activity-summary">{summaryOf(record)}</span>
      </button>
      {open && <Details record={record} pkg={pkg} kept={kept} onOpen={onOpen} />}
    </li>
  )
}

type DetailsProps = Omit<RowProps, "open">

function Details({ record, pkg, kept, onOpen }: DetailsProps) {
  const cause = causeOf(kept, record)
  const answer = answerTo(kept, record)
  return (
    <div className="activity-details">
      <dl>
        <dt>Type</dt>
        <dd>
          <code>{record.typ}</code>
        </dd>
        <dt>From</dt>
        <dd>{record.source}</dd>
        <dt>Stream</dt>
        <dd>
          <code>{record.strm}</code>
        </dd>
        <dt>When</dt>
        <dd>{dateOf(record.ts)}</dd>
        <dt>Event</dt>
        <dd>
          <code>{record.event}</code>
        </dd>
        {record.causedBy !== null && (
          <>
            <dt>Answers</dt>
            <dd>
              {cause ? (
                <button type="button" className="activity-jump" onClick={() => onOpen(cause.event)}>
                  {titleOf(cause, pkg)}
                </button>
              ) : (
                <code>{record.causedBy}</code>
              )}
            </dd>
          </>
        )}
        {answer && (
          <>
            <dt>Answered</dt>
            <dd>
              <button type="button" className="activity-jump" onClick={() => onOpen(answer.event)}>
                {answer.kind}
              </button>
            </dd>
          </>
        )}
      </dl>
      <pre className="activity-payload">{payloadOf(record)}</pre>
    </div>
  )
}
