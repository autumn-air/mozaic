import { useAtomValue } from "@effect/atom-react"
import { Cause } from "effect"
import { AsyncResult } from "effect/reactivity"
import { useState } from "react"
import type { Output } from "../generated/mozaic_ui.ts"
import { outputPagesAtom, pageAtom, paletteAtom } from "./atoms.ts"
import { logicalLines, outputSummary, runStyle } from "./output.ts"
import { Problem } from "./Problem.tsx"

function Page({ hash }: { hash: string }) {
  const result = useAtomValue(pageAtom(hash))
  const palette = useAtomValue(paletteAtom)
  return AsyncResult.match(result, {
    onInitial: () => <pre className="page loading"> </pre>,
    onFailure: (failure) => <Problem text={Cause.pretty(failure.cause)} />,
    onSuccess: ({ value }) =>
      value === null ? (
        <p className="status">This output was cleared from storage.</p>
      ) : (
        <pre className="page">
          {logicalLines(value).map((line) => (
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

function useSummary(pages: readonly string[]) {
  const result = useAtomValue(outputPagesAtom(pages.join(" ")))
  return AsyncResult.isSuccess(result) ? outputSummary(result.value) : null
}

export function OutputView({ output }: { output: Output }) {
  const summary = useSummary(output.pages)
  const [opened, setOpened] = useState(false)
  if (summary !== null && !opened) {
    return (
      <div className="output folded">
        <Summary text={summary} onOpen={() => setOpened(true)} />
      </div>
    )
  }
  return (
    <div className="output">
      {output.dropped > 0 && (
        <p className="dropped">{output.dropped} earlier lines left the scrollback before this finished.</p>
      )}
      {output.pages.map((hash) => (
        <Page key={hash} hash={hash} />
      ))}
    </div>
  )
}
