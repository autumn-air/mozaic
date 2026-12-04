import { codeSpans } from "./problems.ts"

type Props = { text: string; inline?: boolean; className?: string }

export function Problem({ text, inline = false, className }: Props) {
  const said = codeSpans(text).map((part) =>
    part.code ? <code key={part.from}>{part.text}</code> : <span key={part.from}>{part.text}</span>,
  )
  const classes = className === undefined ? "status bad" : `status bad ${className}`
  return inline ? (
    <span className={classes} role="alert">
      {said}
    </span>
  ) : (
    <p className={classes} role="alert">
      {said}
    </p>
  )
}
