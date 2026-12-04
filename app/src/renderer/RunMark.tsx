import type { RunState } from "../generated/mozaic_ui.ts"

const SAID: Readonly<Record<RunState, string>> = {
  working: "Working",
  waiting: "Waiting on you",
  idle: "Idle",
  stopped: "Stopped",
  done: "Done",
  failed: "Failed",
  cancelled: "Stopped by you",
}

export const keyedMarks = (marks: readonly RunState[]) => {
  const seen = new Map<RunState, number>()
  return marks.map((state) => {
    const count = (seen.get(state) ?? 0) + 1
    seen.set(state, count)
    return { key: `${state}-${count}`, state }
  })
}

export function RunMark({ state, said = false }: { state: RunState; said?: boolean }) {
  return said ? (
    <span className={`run-mark ${state}`} role="img" aria-label={SAID[state]} />
  ) : (
    <span className={`run-mark ${state}`} aria-hidden="true" />
  )
}
