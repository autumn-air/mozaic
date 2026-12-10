import { useState } from "react"
import { copiedDetails } from "../problems.ts"
import { Button } from "./Button.tsx"

type Props = {
  title: string
  details: string
  onRetry?: (() => void) | undefined
  onAsk?: (() => void) | undefined
}

export function ProblemCard({ title, details, onRetry, onAsk }: Props) {
  const [copied, setCopied] = useState(false)
  const copy = () => navigator.clipboard.writeText(copiedDetails(title, details)).then(() => setCopied(true))
  return (
    <div className="kit-problem" role="alert">
      <b className="kit-problem-title">{title}</b>
      <pre className="kit-problem-details">{details}</pre>
      <div className="kit-problem-actions">
        {onRetry && (
          <Button emphasis="primary" size="small" onClick={onRetry}>
            Try again
          </Button>
        )}
        {onAsk && (
          <Button size="small" onClick={onAsk}>
            Ask your agent to fix it
          </Button>
        )}
        <Button emphasis="quiet" size="small" onClick={copy}>
          {copied ? "Copied" : "Copy details"}
        </Button>
      </div>
    </div>
  )
}
