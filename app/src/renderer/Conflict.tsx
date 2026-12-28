import { useAtomValue } from "@effect/atom-react"
import { useContext, useLayoutEffect, useRef } from "react"
import type { Action, Conflict, ConflictSide } from "../generated/mozaic_ui.ts"
import { lookOf } from "./actionLook.tsx"
import { ActionNotes } from "./actionNotes.ts"
import { lookAtom } from "./atoms.ts"
import { Badge } from "./kit/Badge.tsx"
import { Button } from "./kit/Button.tsx"
import { describePath, drawWhenLoaded } from "./languages.ts"
import { codeFragment } from "./markdown.ts"

const BY_HAND = "edit by hand"

type Act = (action: Action) => unknown

function SideCode({ side, path }: { side: ConflictSide; path: string }) {
  const holder = useRef<HTMLElement>(null)
  const { bracketsByDepth } = useAtomValue(lookAtom)
  const language = side.language ?? describePath(path)?.name ?? null
  useLayoutEffect(
    () =>
      drawWhenLoaded(() => holder.current?.replaceChildren(codeFragment(side.text, language, null, bracketsByDepth))),
    [side.text, language, bracketsByDepth],
  )
  return (
    <pre className="kit-conflict-code">
      <code ref={holder} />
    </pre>
  )
}

function Pane({ name, side, path, place }: { name: string; side: ConflictSide; path: string; place: string }) {
  return (
    <section className="kit-conflict-side" data-place={place} aria-label={`${name}, ${side.label}`}>
      <h4>
        {name} <span>{side.label}</span>
      </h4>
      <SideCode side={side} path={path} />
    </section>
  )
}

function Resolved({ conflict, side }: { conflict: Conflict; side: ConflictSide }) {
  return (
    <details className="kit-conflict-fold">
      <summary>
        <span aria-hidden="true">✓ </span>
        Resolved: {side.label} <code>{conflict.path}</code>
      </summary>
      <div className="kit-conflict-side" data-place="resolved">
        <SideCode side={side} path={conflict.path} />
      </div>
    </details>
  )
}

export function ConflictView({ conflict, onAct }: { conflict: Conflict; onAct: Act }) {
  const notes = useContext(ActionNotes)
  const { path, index, total, ours, theirs, base, take, context, resolved } = conflict
  if (resolved !== null) return <Resolved conflict={conflict} side={resolved} />
  return (
    <article className="kit-conflict" aria-label={`Conflict ${index} of ${total} in ${path}`}>
      <header>
        <b>{path}</b>
        <Badge text={`Conflict ${index} of ${total}`} tone="warn" />
      </header>
      {context !== null && <code className="kit-conflict-context">{context}</code>}
      <div className="kit-conflict-sides">
        <Pane name="Ours" side={ours} path={path} place="ours" />
        <Pane name="Theirs" side={theirs} path={path} place="theirs" />
      </div>
      {base !== null && (
        <details className="kit-conflict-fold">
          <summary>Show what it was before</summary>
          <Pane name="Before" side={base} path={path} place="base" />
        </details>
      )}
      <div className="kit-conflict-take">
        {take.map((action) => {
          const byHand = action.label.toLowerCase() === BY_HAND
          return (
            <Button
              key={action.label}
              {...lookOf(action, byHand ? "quiet" : "secondary")}
              size="small"
              className={byHand ? "kit-conflict-hand" : undefined}
              onClick={() => onAct(action)}
            >
              {action.label}
            </Button>
          )
        })}
      </div>
      {notes(take)}
    </article>
  )
}
