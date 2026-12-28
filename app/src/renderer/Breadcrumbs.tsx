import { useLayoutEffect, useRef, useState } from "react"
import type { Action, Crumb } from "../generated/mozaic_ui.ts"
import { ChoiceMenu } from "./ChoiceMenu.tsx"
import type { Point } from "./canvas.ts"
import { foldedCrumbs } from "./crumbFold.ts"
import { useWidth } from "./useWidth.ts"

type Props = { crumbs: readonly Crumb[]; onAct: (action: Action) => unknown }

const WIDTH = 460

const useFolded = (crumbs: readonly Crumb[]) => {
  const held = useRef<HTMLElement>(null)
  const measure = useRef<HTMLDivElement>(null)
  const room = useWidth(held, WIDTH)
  const [hidden, setHidden] = useState(0)
  useLayoutEffect(() => {
    const [more, between, ...items] = [...(measure.current?.children ?? [])].map((each) =>
      each instanceof HTMLElement ? each.offsetWidth : 0,
    )
    setHidden(foldedCrumbs(items.slice(0, crumbs.length), room, more ?? 0, between ?? 0))
  }, [crumbs, room])
  return { held, measure, hidden }
}

function Step({ crumb, current, onAct }: { crumb: Crumb; current: boolean; onAct: Props["onAct"] }) {
  const { request, label } = crumb
  if (current || request === null)
    return (
      <span className="kit-crumb" aria-current={current ? "page" : undefined}>
        {label}
      </span>
    )
  return (
    <button type="button" className="kit-crumb" onClick={() => onAct(request)}>
      {label}
    </button>
  )
}

const Between = () => (
  <span className="kit-crumb-between" aria-hidden="true">
    ›
  </span>
)

export function BreadcrumbsView({ crumbs, onAct }: Props) {
  const { held, measure, hidden } = useFolded(crumbs)
  const [at, setAt] = useState<Point>()
  const folded = crumbs.slice(1, hidden + 1)
  const keyed = crumbs.map((crumb, place) => ({ crumb, place, key: `${place}:${crumb.label}` }))
  const shown = keyed.filter(({ place }) => place === 0 || place > hidden)
  return (
    <nav ref={held} className="kit-trail" aria-label="Breadcrumbs">
      <ol>
        {shown.map(({ crumb, place, key }) => (
          <li key={key}>
            {place > 0 && <Between />}
            <Step crumb={crumb} current={place === crumbs.length - 1} onAct={onAct} />
            {place === 0 && hidden > 0 && (
              <>
                <Between />
                <button
                  type="button"
                  className="kit-crumb kit-crumb-more"
                  aria-label={`${folded.length} more steps`}
                  aria-haspopup="menu"
                  aria-expanded={at !== undefined}
                  onClick={(event) => {
                    const box = event.currentTarget.getBoundingClientRect()
                    setAt({ x: box.left, y: box.bottom })
                  }}
                >
                  …
                </button>
              </>
            )}
          </li>
        ))}
      </ol>
      <div ref={measure} className="kit-trail-measure" aria-hidden="true">
        <span className="kit-crumb kit-crumb-more">…</span>
        <Between />
        {keyed.map(({ crumb, place, key }) => (
          <span key={key} className="kit-crumb" data-current={place === crumbs.length - 1 || undefined}>
            {crumb.label}
          </span>
        ))}
      </div>
      {at && (
        <ChoiceMenu
          at={at}
          label="Steps"
          choices={folded.map((crumb) => ({
            label: crumb.label,
            run: () => {
              if (crumb.request !== null) onAct(crumb.request)
            },
          }))}
          onClose={() => setAt(undefined)}
        />
      )}
    </nav>
  )
}
