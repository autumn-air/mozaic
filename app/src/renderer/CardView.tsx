import { type ReactNode, useRef, useState } from "react"
import type { Card as CardBlock, Priority, TimelineEvent } from "../generated/mozaic_ui.ts"
import { Avatar } from "./Avatar.tsx"
import { EVENT_MARKS } from "./cards.ts"
import { type Acting, buttons } from "./KitPage.tsx"
import { badgesOf } from "./kit/Badge.tsx"
import { Card } from "./kit/Card.tsx"
import { tip } from "./kit/tip.ts"
import { leftOut, yields } from "./narrow.ts"
import { usePanelNarrow } from "./usePanelNarrow.ts"

type CardProps = Acting & { card: CardBlock; children: readonly ReactNode[] }

const cardClass = (path: string | null, priority: Priority | null) =>
  [path === null ? null : "file", priority === "drop" ? "drops" : null].filter(Boolean).join(" ") || undefined

export function CardView({ card, children, ...acting }: CardProps) {
  const { person, title, path, said, badges, label, color, actions, rail, priority } = card
  const held = useRef<HTMLSpanElement>(null)
  const measures = yields(priority)
  const narrow = usePanelNarrow(held, measures)
  const [opened, setOpened] = useState(false)
  const folds = narrow && priority === "fold" && children.length > 0
  const shown = !leftOut(priority, narrow) && !(folds && !opened)
  const name = person ?? title ?? path ?? undefined
  const frame = (
    <Card
      label={name}
      color={color}
      className={cardClass(path, priority)}
      head={
        <>
          {measures && <span ref={held} hidden />}
          {folds && (
            <button
              type="button"
              className="kit-card-toggle"
              aria-expanded={opened}
              aria-label={name ?? "What it holds"}
              onClick={() => setOpened(!opened)}
            >
              <span aria-hidden="true">{opened ? "▾" : "▸"}</span>
            </button>
          )}
          {person !== null && !rail && <Avatar name={person} size={20} color={color} />}
          {person !== null && <b className="kit-card-name">{person}</b>}
          {title !== null && <b className="kit-card-name">{title}</b>}
          {path !== null && (
            <code className="kit-card-path" {...tip(path)}>
              <bdi>{path}</bdi>
            </code>
          )}
          {said !== null && <span className="kit-card-said">{said}</span>}
        </>
      }
      end={
        <>
          {badgesOf(badges)}
          {label !== null && <span className="kit-card-label">{label}</span>}
          {buttons(null, actions, acting)}
        </>
      }
    >
      {shown ? children : []}
    </Card>
  )
  if (!rail) return frame
  return (
    <div className="kit-rail-item">
      <span className="kit-rail-gutter">
        {person !== null ? <Avatar name={person} size={32} color={color} /> : <span className="kit-rail-dot" />}
      </span>
      {frame}
    </div>
  )
}

export function EventView({ event: { tone, person, text, when } }: { event: TimelineEvent }) {
  const shown = tone ?? "idle"
  return (
    <div className="kit-rail-item event">
      <span className="kit-rail-gutter">
        <span className={`kit-event-mark ${shown}`} aria-hidden="true">
          {EVENT_MARKS[shown]}
        </span>
      </span>
      <p className="kit-event-text">
        {person !== null && (
          <>
            <Avatar name={person} size={18} />
            <b className="kit-event-who">{person}</b>{" "}
          </>
        )}
        {text}
        {when !== null && <span className="kit-event-when"> {when}</span>}
      </p>
    </div>
  )
}
