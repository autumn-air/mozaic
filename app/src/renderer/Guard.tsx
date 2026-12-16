import { Component, type ErrorInfo, type ReactNode } from "react"
import { useAskAgent } from "./inTerminal.ts"
import { ErrorNotice } from "./kit/ErrorNotice.tsx"
import { askToFix, crashDetails } from "./problems.ts"

type Props = { title: string; children: ReactNode }

type State = { error: unknown; stack: string | null; failed: boolean }

const WORKING: State = { error: null, stack: null, failed: false }

function Stopped({ title, details, onRetry }: { title: string; details: string; onRetry: () => void }) {
  const askAgent = useAskAgent()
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

export class Guard extends Component<Props, State> {
  override state: State = WORKING

  static getDerivedStateFromError(error: unknown): State {
    return { error, stack: null, failed: true }
  }

  override componentDidCatch(_: unknown, info: ErrorInfo) {
    this.setState({ stack: info.componentStack ?? null })
  }

  override render() {
    const { error, stack, failed } = this.state
    if (!failed) return this.props.children
    return (
      <Stopped title={this.props.title} details={crashDetails(error, stack)} onRetry={() => this.setState(WORKING)} />
    )
  }
}
