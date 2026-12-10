import type { CSSProperties, ReactNode } from "react"

type Props = {
  label?: string
  color?: string | null
  head?: ReactNode
  end?: ReactNode
  className?: string
  children?: ReactNode
}

const drawn = (node: ReactNode) =>
  node != null && node !== false && node !== "" && !(Array.isArray(node) && node.length === 0)

const tinted = (color: string | null) => (color === null ? undefined : ({ "--c": `var(--${color})` } as CSSProperties))

export function Card({ label, color = null, head, end, className, children }: Props) {
  return (
    <section
      className={["kit-card", color !== null && "tinted", className].filter(Boolean).join(" ")}
      style={tinted(color)}
      aria-label={label}
    >
      {(drawn(head) || drawn(end)) && (
        <header className="kit-card-head">
          {head}
          {drawn(end) && <span className="kit-card-end">{end}</span>}
        </header>
      )}
      {drawn(children) && <div className="kit-card-body">{children}</div>}
    </section>
  )
}
