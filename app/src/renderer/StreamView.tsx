import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { Option } from "effect"
import { type CSSProperties, useEffect, useEffectEvent, useRef, useState } from "react"
import type { TerminalView } from "../generated/mozaic_ui.ts"
import { lostAtom, type Size, sizeAtom } from "./atoms.ts"
import { reconnect } from "./bridge.ts"
import { Composer } from "./Composer.tsx"
import type { Connection } from "./connection.ts"
import { useFinding } from "./FindBar.tsx"
import { textFinder } from "./find.ts"
import { Problem } from "./Problem.tsx"
import { Problems } from "./Problems.tsx"
import type { Metrics } from "./painter.ts"
import { Focused } from "./panel.ts"
import { answered } from "./requests.ts"
import { StreamEntries } from "./StreamEntries.tsx"
import { TerminalTuned, useMetrics, useTerminalTuning } from "./terminalTuning.ts"

const PINNED_WITHIN = 4
const REFIND_AFTER_MS = 200
const composerInset = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--composer-inset"))

const fit = (metrics: Metrics, width: number, height: number): Size => ({
  columns: Math.max(20, Math.floor(width / metrics.width)),
  rows: Math.max(5, Math.floor(height / metrics.height)),
})

type Props = {
  connection: Connection
  stream: string
  pkg: string
  view: TerminalView
  focused: boolean
}

export function StreamView({ connection, stream, pkg, view, focused }: Props) {
  const lost = useAtomValue(lostAtom)
  const tuned = useTerminalTuning(pkg, view)
  const metrics = useMetrics(tuned)
  const { open } = view
  const setSize = useAtomSet(sizeAtom(stream))
  const [opened, setOpened] = useState(false)
  const [problem, setProblem] = useState<string>()
  const scroller = useRef<HTMLElement>(null)
  const content = useRef<HTMLDivElement>(null)
  const pinned = useRef(true)
  const finding = useFinding("Find in output")
  const register = useEffectEvent(finding.register)
  const refind = useEffectEvent(() => finding.refind())

  useEffect(() => {
    const shown = content.current?.querySelector<HTMLElement>(".blocks")
    if (!opened || !shown) return
    const typing = () => content.current?.querySelector<HTMLElement>(".composer textarea, .composer input")?.focus()
    register(textFinder(shown, typing))
    return () => register(null)
  }, [opened])

  const { active } = finding
  useEffect(() => {
    const shown = content.current?.querySelector(".blocks")
    if (!active || !shown) return
    let waiting: ReturnType<typeof setTimeout> | undefined
    const observer = new MutationObserver(() => {
      clearTimeout(waiting)
      waiting = setTimeout(refind, REFIND_AFTER_MS)
    })
    observer.observe(shown, { childList: true, subtree: true, characterData: true })
    return () => {
      clearTimeout(waiting)
      observer.disconnect()
    }
  }, [active])

  useEffect(() => {
    const view = scroller.current
    if (!view) return
    let last: Size | undefined
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) return
      const next = fit(metrics, entry.contentRect.width - 2 * composerInset, entry.contentRect.height)
      if (last?.columns === next.columns && last.rows === next.rows) return
      const first = last === undefined
      last = next
      setSize(Option.some(next))
      if (!first) return
      answered({ connection, stream }, `${pkg}/${open}`, JSON.stringify(next)).then(
        () => setOpened(true),
        (error: unknown) => setProblem(String(error)),
      )
    })
    observer.observe(view)
    return () => observer.disconnect()
  }, [connection, stream, pkg, open, metrics, setSize])

  useEffect(() => {
    const view = scroller.current
    if (!view || !content.current) return
    const onScroll = () => {
      pinned.current = view.scrollTop > -PINNED_WITHIN
    }
    const observer = new ResizeObserver(() => {
      if (pinned.current) view.scrollTop = 0
    })
    view.addEventListener("scroll", onScroll)
    observer.observe(content.current)
    return () => {
      view.removeEventListener("scroll", onScroll)
      observer.disconnect()
    }
  }, [])

  const follow = () => {
    pinned.current = true
    if (scroller.current) scroller.current.scrollTop = 0
  }

  return (
    <Focused value={focused}>
      <TerminalTuned value={tuned}>
        <div
          className="stream-frame"
          style={{ "--term-font": tuned.family, "--term-font-size": `${tuned.fontSize}px` } as CSSProperties}
          onKeyDownCapture={finding.keyed}
        >
          {finding.bar}
          <main ref={scroller} className="stream" data-spacing={tuned.spacing}>
            <div ref={content} className="content">
              {problem && <Problem text={problem} />}
              {opened && (
                <>
                  <StreamEntries stream={stream} pkg={pkg} connection={connection} />
                  <Problems connection={connection} stream={stream} />
                  {!lost && <Composer connection={connection} stream={stream} metrics={metrics} onSent={follow} />}
                </>
              )}
              {lost && <Lost />}
            </div>
          </main>
        </div>
      </TerminalTuned>
    </Focused>
  )
}

export function Lost() {
  const lost = useAtomValue(lostAtom)
  if (lost === "restarting") return <p className="divider lost">mozaicd restarting…</p>
  return (
    <p className="divider lost">
      mozaicd stopped ·
      <button type="button" onClick={reconnect}>
        Reconnect
      </button>
    </p>
  )
}
