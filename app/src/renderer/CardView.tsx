import type { ReactNode } from "react"
import type { Card as CardBlock, TimelineEvent } from "../generated/mozaic_ui.ts"
import { Avatar } from "./Avatar.tsx"
import { EVENT_MARKS } from "./cards.ts"
import { type Acting, buttons } from "./KitPage.tsx"
import { badgesOf } from "./kit/Badge.tsx"
import { Card } from "./kit/Card.tsx"
import { tip } from "./kit/tip.ts"

type CardProps = Acting & { card: CardBlock; children: readonly ReactNode[] }

export function CardView({ card, children, ...acting }: CardProps) {
  const { person, title, path, said, badges, label, color, actions, rail } = card
  const frame = (
    <Card
      label={person ?? title ?? path ?? undefined}
      color={color}
      className={path === null ? undefined : "file"}
      head={
        <>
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
      {children}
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
