import { type ReactNode, useContext, useEffect, useState } from "react"
import { ErrorInboxContext, errorKey } from "../errorInbox.ts"
import { Here } from "../panel.ts"
import { copiedError } from "../problems.ts"
import { Button } from "./Button.tsx"

type Props = {
  line: ReactNode
  plain: string
  details: string | null
  where?: string | undefined
  compact?: boolean
  className?: string | undefined
  onRetry?: (() => void) | undefined
  onAsk?: (() => void) | undefined
  onClose?: (() => void) | undefined
}

const classes = (compact: boolean, className: string | undefined) =>
  ["kit-error", compact ? "compact" : null, className].filter(Boolean).join(" ")

function Kept({ plain, details, workspace }: { plain: string; details: string | null; workspace: string | undefined }) {
  const inbox = useContext(ErrorInboxContext)
  useEffect(() => {
    const key = errorKey(plain, details ?? "")
    inbox.keep(key, plain, details ?? "", workspace)
    return () => inbox.drop(key)
  }, [inbox, plain, details, workspace])
  return null
}

export function ErrorNotice({
  line,
  plain,
  details,
  where,
  compact = false,
  className,
  onRetry,
  onAsk,
  onClose,
}: Props) {
  const here = useContext(Here)
  const [closed, setClosed] = useState<string>()
  const [copied, setCopied] = useState(false)
  const identity = `${plain}\n${details ?? ""}`
  if (closed === identity) return null
  const copy = () =>
    navigator.clipboard.writeText(copiedError(plain, where ?? here?.name, details)).then(() => setCopied(true))
  const close = () => {
    setClosed(identity)
    onClose?.()
  }
  const actions = (inline: boolean) => (
    <div className="kit-error-actions">
      {onRetry && !inline && (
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
        {copied ? "Copied" : "Copy"}
      </Button>
    </div>
  )
  return (
    <div className={classes(compact, className)} role="alert">
      <Kept plain={plain} details={details} workspace={here?.workspace} />
      <span className="kit-error-mark" aria-hidden="true">
        ✕
      </span>
      <div className="kit-error-body">
        {compact ? (
          <>
            <details className="kit-error-fold">
              <summary>
                <b className="kit-error-line">{line}</b>
                <span className="kit-error-more">More</span>
              </summary>
              {details !== null && <pre className="kit-error-details">{details}</pre>}
              {actions(true)}
            </details>
            {onRetry && (
              <Button emphasis="primary" size="small" onClick={onRetry}>
                Try again
              </Button>
            )}
          </>
        ) : (
          <>
            <b className="kit-error-line">{line}</b>
            {details !== null && (
              <details className="kit-error-fold">
                <summary>
                  <span className="kit-error-more">Details</span>
                </summary>
                <pre className="kit-error-details">{details}</pre>
              </details>
            )}
            {actions(false)}
          </>
        )}
      </div>
      <button type="button" className="kit-error-close" aria-label="Close" onClick={close}>
        ×
      </button>
    </div>
  )
}
