import { useRef, useState } from "react"
import type { StreamEntry } from "../generated/mozaic_ui.ts"
import type { Connection } from "./connection.ts"
import { CopyTitle, EntryMenu, InChat, type Point, selectedWithin, ToneChip, useNow } from "./EntryParts.tsx"
import { useEntries } from "./entries.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { Button } from "./kit/Button.tsx"
import { duration } from "./output.ts"
import { Problem } from "./Problem.tsx"
import { StopButton } from "./StopButton.tsx"
import { countdownChip } from "./stream.ts"
import { EntryThreads } from "./Threads.tsx"
import { inEditable } from "./textMenu.ts"
import { entrySubject } from "./threads.ts"

const SAID_BY_YOU = "@"

type Props = {
  connection: Connection
  stream: string
  pkg: string
  entry: StreamEntry
  open: boolean
  onToggle: () => void
}

export function ChatEntry({ connection, stream, pkg, entry, open, onToggle }: Props) {
  const [problem, setProblem] = useState<string>()
  const [menuAt, setMenuAt] = useState<Point>()
  const { run } = useEntries({ connection, stream, pkg, onProblem: setProblem, onAsk: () => {} })
  const holder = useRef<HTMLElement>(null)
  const countsTo = entry.countsTo === null ? null : Number(entry.countsTo)
  const now = useNow(countsTo !== null)
  const threadKey = entrySubject(pkg, stream, entry.id)
  const signed = entry.sign !== null
  const byOthers = signed && entry.sign !== SAID_BY_YOU
  const flagged = entry.tone === "warn" || entry.tone === "bad"
  const ending = countsTo !== null || flagged
  const tookFor = entry.durationMs === null ? null : duration(Number(entry.durationMs))
  return (
    <>
      <article
        className={`chat-turn ${entry.tone}`}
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
        <div className={signed ? "chat-said" : "chat-said own"}>
          <div className="chat-bubble">
            {byOthers && <span className="chat-sign">{entry.sign}</span>}
            <span className="prompt">{entry.title}</span>
          </div>
          {entry.about.length > 0 && <span className="chat-about">{entry.about.join(" · ")}</span>}
          <div className="chat-tools">
            <CopyTitle title={entry.title} />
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
          </div>
        </div>
        {(entry.stop || entry.buttons.length > 0) && (
          <div className="chat-buttons">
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
          </div>
        )}
        {problem && <Problem text={problem} />}
        {entry.body.length > 0 && entry.opens === "asLeft" && (
          <button
            type="button"
            className="chat-fold"
            aria-expanded={open}
            onMouseDown={(event) => event.preventDefault()}
            onClick={onToggle}
          >
            {open ? "Hide reply" : "Show reply"}
          </button>
        )}
        {open && entry.body.length > 0 && (
          <InChat.Provider value>
            <KitBlocks connection={connection} stream={stream} pkg={pkg} blocks={entry.body} className="chat-body" />
          </InChat.Provider>
        )}
        {open && tookFor !== null && !ending && <p className="chat-ending">{tookFor}</p>}
        {ending && (
          <p className="chat-ending">
            <ToneChip
              chip={countsTo === null ? entry.chip : countdownChip(countsTo, now)}
              tone={entry.tone}
              counting={countsTo !== null}
            />
            {entry.note !== null && <span>{entry.note}</span>}
          </p>
        )}
      </article>
      {open && entry.body.length > 0 && (
        <EntryThreads connection={connection} panel={stream} subject={threadKey} holder={holder} />
      )}
    </>
  )
}
