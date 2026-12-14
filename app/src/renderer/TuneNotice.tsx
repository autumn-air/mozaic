import { useAtom } from "@effect/atom-react"
import { Effect } from "effect"
import { useState } from "react"
import { tuneNoticeSeenAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { TUNE } from "./kinds.ts"
import { Button } from "./kit/Button.tsx"
import { Card } from "./kit/Card.tsx"
import { failure } from "./requests.ts"
import { TUNE_NOTICE } from "./welcome.ts"

export const TUNE_ENABLED = ["enabled"] as const

export function TuneNotice({ connection }: { connection: Connection }) {
  const [seen, setSeen] = useAtom(tuneNoticeSeenAtom)
  const [problem, setProblem] = useState<string>()
  if (seen) return null
  const turnOff = () => {
    setProblem(undefined)
    Effect.runPromise(connection.saveSetting(TUNE, TUNE_ENABLED, false)).then(
      () => setSeen(true),
      (error: unknown) => setProblem(failure(error)),
    )
  }
  return (
    <Card
      className="tune-notice"
      label={TUNE_NOTICE.title}
      head={
        <>
          <b className="kit-card-name">{TUNE_NOTICE.title}</b>
          <span className="kit-card-said">{TUNE_NOTICE.said}</span>
        </>
      }
    >
      <p className="tune-notice-how">{TUNE_NOTICE.how}</p>
      {problem && <p className="kit-check-detail">{problem}</p>}
      <div className="kit-buttons">
        <Button emphasis="primary" size="small" onClick={() => setSeen(true)}>
          {TUNE_NOTICE.keep}
        </Button>
        <Button size="small" onClick={turnOff}>
          {TUNE_NOTICE.turnOff}
        </Button>
      </div>
    </Card>
  )
}
