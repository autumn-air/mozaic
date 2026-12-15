import { useAtomValue } from "@effect/atom-react"
import { Cause } from "effect"
import { AsyncResult } from "effect/reactivity"
import { useMemo, useState } from "react"
import type { Output } from "../generated/mozaic_ui.ts"
import { outputPagesAtom, pageAtom, paletteAtom } from "./atoms.ts"
import { More, useRows } from "./More.tsx"
import { type Line, logicalLines, outputSummary, runStyle } from "./output.ts"
import { Problem } from "./Problem.tsx"
import { useTextScale } from "./panelsKept.ts"
import { scaledStyle } from "./textSize.ts"
import { lastRows } from "./windowing.ts"

function Lines({ lines }: { lines: readonly Line[] }) {
  const palette = useAtomValue(paletteAtom)
  const paged = useRows(lines.length)
  return (
    <pre className="page">
      <More hidden={paged.hidden} onMore={paged.grow} />
      {lastRows(lines, paged.shown).map((line) => (
        <div key={line.at} className="line">
          {line.runs.length === 0
            ? " "
            : line.runs.map((run) => (
                <span key={run.column} style={runStyle(palette, run)}>
                  {run.text}
                </span>
              ))}
        </div>
      ))}
    </pre>
  )
}

function Page({ hash }: { hash: string }) {
  const result = useAtomValue(pageAtom(hash))
  return AsyncResult.match(result, {
    onInitial: () => <pre className="page loading"> </pre>,
    onFailure: (failure) => <Problem text={Cause.pretty(failure.cause)} />,
    onSuccess: ({ value }) =>
      value === null ? (
        <p className="status">This output was cleared from storage.</p>
      ) : (
        <Lines lines={logicalLines(value)} />
      ),
  })
}

function Summary({ text, onOpen }: { text: string; onOpen: () => void }) {
  return (
    <button type="button" className="output-summary" onClick={onOpen}>
      <span>{text}</span>
      <span className="output-summary-action">Show the output</span>
    </button>
  )
}

function useWhole(pages: readonly string[]) {
  const result = useAtomValue(outputPagesAtom(pages.join(" ")))
  const pageLines = AsyncResult.isSuccess(result) ? result.value : null
  const whole = useMemo(
    () => (pageLines === null ? null : logicalLines(pageLines.flatMap((page) => page ?? []))),
    [pageLines],
  )
  const cleared = pageLines?.some((page) => page === null) === true
  return { summary: pageLines === null ? null : outputSummary(pageLines), whole, cleared }
}

export function OutputView({ output, stream }: { output: Output; stream: string }) {
  const { summary, whole, cleared } = useWhole(output.pages)
  const style = scaledStyle(useTextScale(stream))
  const [opened, setOpened] = useState(false)
  if (summary !== null && !opened) {
    return (
      <div className="output folded" style={style}>
        <Summary text={summary} onOpen={() => setOpened(true)} />
      </div>
    )
  }
  return (
    <div className="output" style={style}>
      {output.dropped > 0 && (
        <p className="dropped">{output.dropped} earlier lines left the scrollback before this finished.</p>
      )}
      {cleared && <p className="status">Part of this output was cleared from storage.</p>}
      {whole === null ? output.pages.map((hash) => <Page key={hash} hash={hash} />) : <Lines lines={whole} />}
    </div>
  )
}
