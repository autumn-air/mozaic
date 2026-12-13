import { useAtomValue } from "@effect/atom-react"
import { aboutAtom, answer, claimedCommandsAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { claudeOf, fromClaudeTip } from "./fromClaude.ts"
import { CLAIMED_COMMANDS } from "./hosts.ts"
import { Badge } from "./kit/Badge.tsx"
import { tip } from "./kit/tip.ts"
import { useShowPanel } from "./PanelChip.tsx"

type Props = { connection: Connection; stream: string; block: string; onProblem: (problem: string) => void }

export function FromClaude({ connection, stream, block, onProblem }: Props) {
  const claimed = answer(useAtomValue(claimedCommandsAtom(CLAIMED_COMMANDS, stream, "{}")))
  const claude = claimed === undefined ? null : claudeOf(claimed, block)
  return claude === null ? null : <Ran connection={connection} claude={claude} onProblem={onProblem} />
}

type RanProps = { connection: Connection; claude: string; onProblem: (problem: string) => void }

function Ran({ connection, claude, onProblem }: RanProps) {
  const showPanel = useShowPanel(connection, onProblem)
  const about = useAtomValue(aboutAtom).get(claude)
  const hover = fromClaudeTip(about === undefined ? null : (about.name ?? about.cwd ?? "its terminal"))
  const badge = <Badge text="from Claude" color="purple" {...tip(hover)} />
  if (about === undefined) return badge
  return (
    <button
      type="button"
      className="from-claude"
      aria-label={hover}
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => showPanel(claude)}
    >
      {badge}
    </button>
  )
}
