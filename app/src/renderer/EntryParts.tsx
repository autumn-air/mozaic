import { useAtomValue } from "@effect/atom-react"
import { toJson } from "@mozaic/wit-json"
import { Schema } from "effect"
import { createContext, useEffect, useEffectEvent, useState } from "react"
import { Entry, type StreamEntry, type Tone } from "../generated/mozaic_ui.ts"
import { streamMenusAtom } from "./atoms.ts"
import { type Choice, ChoiceMenu } from "./ChoiceMenu.tsx"
import type { Connection } from "./connection.ts"
import { useEntries } from "./entries.ts"
import { Button } from "./kit/Button.tsx"
import { answered } from "./requests.ts"
import { useSelectionMenu } from "./Selections.tsx"
import { entrySelection } from "./selections.ts"
import { spokenChip } from "./stream.ts"

const COPIED_FOR = 1500

export const InChat = createContext(false)
const decodeEntries = Schema.decodeUnknownSync(Schema.Array(Entry))

export const toneClass = (tone: Tone) => (tone === "idle" || tone === "info" ? "muted" : tone)

export function ToneChip({ chip, tone, counting }: { chip: string; tone: Tone; counting?: boolean }) {
  const spoken = spokenChip(chip, tone)
  return (
    <span className={`chip ${toneClass(tone)}`} data-counting={counting || undefined}>
      <span aria-hidden={spoken !== null || undefined}>{chip}</span>
      {spoken !== null && <span className="sr-only">{spoken}</span>}
    </span>
  )
}

const COUNTDOWN_TICK_MS = 250

export const useNow = (ticking: boolean) => {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    if (!ticking) return
    setNow(Date.now())
    const timer = setInterval(() => setNow(Date.now()), COUNTDOWN_TICK_MS)
    return () => clearInterval(timer)
  }, [ticking])
  return now
}

export const selectedWithin = (holder: Element) => {
  const selected = getSelection()
  return selected !== null && !selected.isCollapsed && holder.contains(selected.anchorNode)
}

export type Point = { readonly x: number; readonly y: number }

type MenuProps = {
  connection: Connection
  stream: string
  pkg: string
  entry: StreamEntry
  at: Point | undefined
  onOpen: (at: Point) => void
  onClose: () => void
  onProblem: (problem: string) => void
}

type Added = { readonly pkg: string; readonly entries: readonly Entry[] }

export function EntryMenu({ connection, stream, pkg, entry, at, onOpen, onClose, onProblem }: MenuProps) {
  const [added, setAdded] = useState<readonly Added[]>([])
  const menus = useAtomValue(streamMenusAtom).filter(({ value }) => value.source === pkg)
  const { run, runAs } = useEntries({ connection, stream, pkg, onProblem, onAsk: () => {} })
  const actionsFor = useSelectionMenu(connection)

  const fetched = useEffectEvent(() => {
    setAdded([])
    Promise.all(
      menus.map(({ pkg: from, value }) =>
        answered({ connection, stream }, `${from}/${value.request}`, toJson({ id: entry.id })).then(
          (entries): Added => ({ pkg: from, entries: decodeEntries(entries) }),
        ),
      ),
    ).then(setAdded, (error: unknown) => onProblem(error instanceof Error ? error.message : String(error)))
  })

  const opening = at !== undefined
  useEffect(() => {
    if (opening) fetched()
  }, [opening])

  const choices: readonly Choice[] = [
    ...entry.menu.map((choice) => ({ label: choice.label, run: () => run(choice) })),
    ...added.flatMap(({ pkg: from, entries }) =>
      entries.map((choice) => ({ label: choice.label, run: () => runAs(from, choice) })),
    ),
    ...(at === undefined ? [] : actionsFor(entrySelection(stream, pkg, entry.id, entry.title), at)),
  ]

  return (
    <>
      <Button
        emphasis="quiet"
        size="small"
        className="block-menu"
        aria-label={`Actions for ${entry.title}`}
        aria-haspopup="menu"
        aria-expanded={opening}
        onMouseDown={(event) => event.preventDefault()}
        onClick={(event) => {
          const box = event.currentTarget.getBoundingClientRect()
          onOpen({ x: box.left, y: box.bottom + 4 })
        }}
      >
        ⋮
      </Button>
      {at && choices.length > 0 && (
        <ChoiceMenu at={at} label={`Actions for ${entry.title}`} choices={choices} onClose={onClose} />
      )}
    </>
  )
}

export function CopyTitle({ title }: { title: string }) {
  const [copied, setCopied] = useState(false)

  useEffect(() => {
    if (!copied) return
    const timer = setTimeout(() => setCopied(false), COPIED_FOR)
    return () => clearTimeout(timer)
  }, [copied])

  return (
    <button
      type="button"
      className="copy"
      aria-label={copied ? "Copied" : "Copy"}
      data-copied={copied || undefined}
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => navigator.clipboard.writeText(title).then(() => setCopied(true))}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        {copied ? (
          <path d="M3 8.5l3 3 7-7" />
        ) : (
          <>
            <rect x="5.5" y="5.5" width="8" height="8" rx="1.5" />
            <path d="M10.5 5.5V4A1.5 1.5 0 0 0 9 2.5H4A1.5 1.5 0 0 0 2.5 4v5A1.5 1.5 0 0 0 4 10.5h1.5" />
          </>
        )}
      </svg>
    </button>
  )
}
