import { useAskAgent } from "./inTerminal.ts"
import { ProblemCard } from "./kit/ProblemCard.tsx"
import { askToFix, couldntDraw } from "./problems.ts"

type Props = { name: string | null | undefined; details: string; onRetry: () => void }

export function QueryProblem({ name, details, onRetry }: Props) {
  const askAgent = useAskAgent()
  const title = couldntDraw(name)
  return <ProblemCard title={title} details={details} onRetry={onRetry} onAsk={askAgent(askToFix(title, details))} />
}
