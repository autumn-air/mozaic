import { type KeyboardEvent, useEffect, useEffectEvent, useRef, useState } from "react"
import type { PageKey } from "../main/pageKeys.ts"
import { type Findable, type Found, findQuery, stepped } from "./find.ts"
import { ChevronDownIcon, ChevronUpIcon } from "./icons.tsx"
import { Button } from "./kit/Button.tsx"

type Props = {
  label: string
  initial: string
  count: number
  at: number | null
  onFind: (query: string, matchCase: boolean) => void
  onStep: (by: 1 | -1) => void
  onClose: () => void
}

const counted = (query: string, count: number, at: number | null) => {
  if (query === "") return ""
  if (count === 0) return "No matches"
  return at === null ? `${count} found` : `${at + 1} of ${count}`
}

export function FindBar({ label, initial, count, at, onFind, onStep, onClose }: Props) {
  const [query, setQuery] = useState(initial)
  const [matchCase, setMatchCase] = useState(false)
  const field = useRef<HTMLInputElement>(null)

  const started = useEffectEvent(() => {
    field.current?.select()
    onFind(initial, false)
  })

  useEffect(() => started(), [])

  const changed = (next: string, nextCase: boolean) => {
    setQuery(next)
    setMatchCase(nextCase)
    onFind(next, nextCase)
  }

  const keyed = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter") {
      event.preventDefault()
      onStep(event.shiftKey ? -1 : 1)
    } else if (event.key === "Escape") {
      event.preventDefault()
      onClose()
    }
  }

  return (
    <search className="find-bar">
      <input
        ref={field}
        type="text"
        className="find-field"
        aria-label={label}
        placeholder={label}
        spellCheck={false}
        value={query}
        onChange={(event) => changed(event.target.value, matchCase)}
        onKeyDown={keyed}
      />
      <span className="find-count" aria-live="polite">
        {counted(query, count, at)}
      </span>
      <Button
        emphasis="quiet"
        size="small"
        icon={<ChevronUpIcon />}
        aria-label="Previous match"
        title="Previous match (⇧⌘G)"
        disabled={count === 0}
        onClick={() => onStep(-1)}
      />
      <Button
        emphasis="quiet"
        size="small"
        icon={<ChevronDownIcon />}
        aria-label="Next match"
        title="Next match (⌘G)"
        disabled={count === 0}
        onClick={() => onStep(1)}
      />
      <Button
        emphasis="quiet"
        size="small"
        aria-pressed={matchCase}
        title="Match case"
        onClick={() => changed(query, !matchCase)}
      >
        Aa
      </Button>
      <Button emphasis="quiet" size="small" onClick={onClose}>
        Done
      </Button>
    </search>
  )
}

type Query = { readonly query: string; readonly matchCase: boolean }

const NOTHING: Found = { count: 0, at: null }

export const useFinding = (label: string) => {
  const [opened, setOpened] = useState<{ readonly times: number; readonly initial: string } | null>(null)
  const [found, setFound] = useState<Found>(NOTHING)
  const findable = useRef<Findable | null>(null)
  const last = useRef<Query | null>(null)

  const find = (query: string, matchCase: boolean) => {
    last.current = { query, matchCase }
    const count = findable.current ? findable.current.find(query, matchCase) : 0
    if (count === null) return
    const at = count > 0 ? 0 : null
    if (at !== null) findable.current?.show(at)
    setFound({ count, at })
  }

  const step = (by: 1 | -1) => {
    if (findable.current?.step) return findable.current.step(by)
    const at = stepped(found.at, found.count, by)
    if (at !== null) findable.current?.show(at)
    setFound({ count: found.count, at })
  }

  const refind = (showing = false) => {
    if (last.current === null) return
    const count = findable.current ? findable.current.find(last.current.query, last.current.matchCase) : 0
    if (count === null) return
    const at = found.at === null || count === 0 ? null : Math.min(found.at, count - 1)
    if (showing && at !== null) findable.current?.show(at)
    setFound({ count, at })
  }

  const close = () => {
    findable.current?.clear()
    last.current = null
    setOpened(null)
    setFound(NOTHING)
    findable.current?.focus()
  }

  const openOn = (selected: string) => {
    const initial = findQuery(selected) || (last.current?.query ?? "")
    setOpened((was) => ({ times: (was?.times ?? 0) + 1, initial }))
  }

  const open = () => {
    const selected = findable.current?.selected() ?? ""
    if (typeof selected === "string") openOn(selected)
    else void selected.then(openOn)
  }

  const pressed = (key: PageKey) => {
    if (key === "find") open()
    else if (opened !== null) step(key === "next" ? 1 : -1)
  }

  const keyed = (event: KeyboardEvent) => {
    if (!event.metaKey || event.altKey || event.ctrlKey) return
    const key = event.key.toLowerCase()
    if (key === "f") {
      event.preventDefault()
      open()
    } else if (key === "g" && opened !== null) {
      event.preventDefault()
      step(event.shiftKey ? -1 : 1)
    }
  }

  const register = (next: Findable | null) => {
    findable.current?.clear()
    findable.current = next
    next?.reports?.(setFound)
    if (next) refind(true)
  }

  const bar = opened && (
    <FindBar
      key={opened.times}
      label={label}
      initial={opened.initial}
      count={found.count}
      at={found.at}
      onFind={find}
      onStep={step}
      onClose={close}
    />
  )

  return { bar, active: opened !== null, keyed, pressed, register, refind }
}
