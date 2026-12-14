import { useCallback, useEffect, useState } from "react"
import type { Setup, SetupFix } from "../main/setup.ts"
import { Button } from "./kit/Button.tsx"
import { Skeleton } from "./kit/Skeleton.tsx"
import { askNewTerminalTyping } from "./menu.ts"
import { RunMark } from "./RunMark.tsx"
import { CHECK_STATES } from "./section.ts"
import { type SetupRow, setupRows } from "./setupCheck.ts"

export const useSetup = () => {
  const [setup, setSetup] = useState<Setup | undefined>()
  const look = useCallback(() => {
    setSetup(undefined)
    window.mozaic.setupCheck().then(setSetup, (error: unknown) => setSetup({ failed: String(error) }))
  }, [])
  useEffect(look, [look])
  return { setup, look }
}

const fixed = (fix: SetupFix) => {
  if ("visit" in fix) window.open(fix.visit)
  else askNewTerminalTyping(fix.run)
}

function SetupLine({ row }: { row: SetupRow }) {
  const { fix } = row
  return (
    <li className={`kit-check ${row.tone}`}>
      <RunMark state={CHECK_STATES[row.tone]} said />
      <span className="kit-check-text">
        <span>{row.label}</span>
        {row.detail !== null && <span className="kit-check-detail">{row.detail}</span>}
      </span>
      {fix !== null && row.fixLabel !== null && (
        <span className="kit-check-chips">
          <Button emphasis="quiet" size="small" onClick={() => fixed(fix)}>
            {row.fixLabel}
          </Button>
        </span>
      )}
    </li>
  )
}

export function SetupList({ setup, onLookAgain }: { setup: Setup | undefined; onLookAgain: () => void }) {
  if (setup === undefined) return <Skeleton label="Checking your setup…" rows={3} />
  if (setup.failed !== undefined)
    return (
      <div className="setup-check-failed">
        <span className="kit-check-detail">Couldn't check your setup: {setup.failed}</span>
        <Button emphasis="quiet" size="small" onClick={onLookAgain}>
          Check again
        </Button>
      </div>
    )
  return (
    <div className="setup-check">
      <ul className="kit-checklist" aria-label="Your setup">
        {setupRows(setup.checks).map((row) => (
          <SetupLine key={row.label} row={row} />
        ))}
      </ul>
      <Button emphasis="quiet" size="small" onClick={onLookAgain}>
        Check again
      </Button>
    </div>
  )
}

export function SetupCheck() {
  const { setup, look } = useSetup()
  return <SetupList setup={setup} onLookAgain={look} />
}
