import { useAskAgent } from "./inTerminal.ts"
import { ErrorNotice } from "./kit/ErrorNotice.tsx"
import { askToFix, couldntDraw } from "./problems.ts"

type Props = { name: string | null | undefined; details: string; onRetry: () => void }

export function QueryProblem({ name, details, onRetry }: Props) {
  const askAgent = useAskAgent()
  const title = couldntDraw(name)
  return (
    <ErrorNotice
      line={title}
      plain={title}
      details={details}
      onRetry={onRetry}
      onAsk={askAgent(askToFix(title, details))}
    />
  )
}
