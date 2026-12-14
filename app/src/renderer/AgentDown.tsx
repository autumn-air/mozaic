import { useEffect } from "react"
import { BannerView } from "./KitPage.tsx"
import { Button } from "./kit/Button.tsx"
import { AGENT_DOWN } from "./problems.ts"
import { SetupList, useSetup } from "./SetupCheck.tsx"
import { stillNeeded } from "./setupCheck.ts"

type Props = { reason: string; onTryAgain: () => void }

const NO_ACTING = { pending: undefined, onAct: () => {} }

export const agentDownDetail = (reason: string) =>
  `${reason === "" ? "Something your agent needs is missing." : `${reason.replace(/\.$/, "")}.`} Fix it below, then try again.`

export function AgentDown({ reason, onTryAgain }: Props) {
  const { setup, look } = useSetup()
  const ready = setup?.checks !== undefined && stillNeeded(setup.checks).length === 0
  useEffect(() => {
    if (ready) onTryAgain()
  }, [ready, onTryAgain])
  return (
    <div className="agent-down">
      <BannerView
        {...NO_ACTING}
        banner={{
          tone: "warn",
          title: AGENT_DOWN,
          detail: agentDownDetail(reason),
          output: null,
          primary: null,
          actions: [],
          details: null,
        }}
      />
      <SetupList setup={setup} onLookAgain={look} />
      <Button emphasis="primary" size="small" onClick={onTryAgain}>
        Try again
      </Button>
    </div>
  )
}
