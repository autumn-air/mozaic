import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { type KeyboardEvent, useContext, useEffect, useRef, useState } from "react"
import { searchAtom, searchHitsAtom } from "./atoms.ts"
import { scrollBehavior } from "./motion.ts"
import { Focused } from "./panel.ts"

type Props = { stream: string; onShell: () => void }

export function SearchInput({ stream, onShell }: Props) {
  const query = useAtomValue(searchAtom(stream))
  const setQuery = useAtomSet(searchAtom(stream))
  const { found, of } = useAtomValue(searchHitsAtom(stream))
  const [at, setAt] = useState(-1)
  const field = useRef<HTMLInputElement>(null)
  const focused = useContext(Focused)

  useEffect(() => {
    if (focused) field.current?.focus({ preventScroll: true })
  }, [focused])

  const leave = () => {
    setQuery("")
    onShell()
  }

  const jump = (step: number) => {
    const hits = [...document.querySelectorAll(`[data-hit-of="${CSS.escape(stream)}"]`)]
    if (hits.length === 0) return
    const next = at < 0 ? (step > 0 ? hits.length - 1 : 0) : (at + step + hits.length) % hits.length
    hits[next]?.scrollIntoView({ block: "center", behavior: scrollBehavior() })
    setAt(next)
  }

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Escape" || (event.key === "Backspace" && query === "")) {
      event.preventDefault()
      leave()
    }
    if (event.key === "Enter") {
      event.preventDefault()
      jump(event.shiftKey ? 1 : -1)
    }
  }

  return (
    <div className="search-input">
      <span className="at search-at">? Search</span>
      <input
        ref={field}
        aria-label="Search this terminal's commands and prompts"
        placeholder="Search commands and prompts · ⏎ next, ⇧⏎ back, ⌫ for the shell"
        value={query}
        onChange={(event) => {
          setQuery(event.currentTarget.value)
          setAt(-1)
        }}
        onKeyDown={onKeyDown}
      />
      {query.trim() !== "" && (
        <span className="hint search-count">
          {found} of {of}
        </span>
      )}
    </div>
  )
}
