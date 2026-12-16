import { useAskAgent } from "./inTerminal.ts"
import { ErrorNotice } from "./kit/ErrorNotice.tsx"
import { askToFix, codeSpans, firstLine } from "./problems.ts"

type Props = {
  text: string
  inline?: boolean
  className?: string
  where?: string | undefined
  onRetry?: (() => void) | undefined
  onClose?: (() => void) | undefined
}

export function Problem({ text, inline = false, className, where, onRetry, onClose }: Props) {
  const askAgent = useAskAgent()
  const { first, rest } = firstLine(text)
  const said = codeSpans(first).map((part) =>
    part.code ? <code key={part.from}>{part.text}</code> : <span key={part.from}>{part.text}</span>,
  )
  return (
    <ErrorNotice
      line={said}
      plain={first}
      details={rest === "" ? null : text}
      where={where}
      compact={inline}
      className={className}
      onRetry={onRetry}
      onAsk={askAgent(askToFix(first, text))}
      onClose={onClose}
    />
  )
}
