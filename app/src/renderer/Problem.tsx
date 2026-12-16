import { useAskAgent } from "./inTerminal.ts"
import { ErrorNotice } from "./kit/ErrorNotice.tsx"
import { isPlain, plainLine } from "./plainErrors.ts"
import { askToFix, codeSpans } from "./problems.ts"

type Props = {
  text: string
  inline?: boolean
  className?: string
  label?: string | undefined
  where?: string | undefined
  onRetry?: (() => void) | undefined
  onClose?: (() => void) | undefined
}

export function Problem({ text, inline = false, className, label, where, onRetry, onClose }: Props) {
  const askAgent = useAskAgent()
  const plain = plainLine(text, label)
  const details = isPlain(text) ? null : text
  const said = codeSpans(plain).map((part) =>
    part.code ? <code key={part.from}>{part.text}</code> : <span key={part.from}>{part.text}</span>,
  )
  return (
    <ErrorNotice
      line={said}
      plain={plain}
      details={details}
      where={where}
      compact={inline}
      className={className}
      onRetry={onRetry}
      onAsk={askAgent(askToFix(plain, text))}
      onClose={onClose}
    />
  )
}
