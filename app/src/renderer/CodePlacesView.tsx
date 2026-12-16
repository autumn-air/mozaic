import { useContext, useLayoutEffect, useRef } from "react"
import type { CodePlace } from "../generated/mozaic_ui.ts"
import { markRange, placeGroups, shownLine } from "./codePlaces.ts"
import { home } from "./home.ts"
import { tip } from "./kit/tip.ts"
import { describePath, drawWhenLoaded } from "./languages.ts"
import { codeFragment } from "./markdown.ts"
import { OpenBeside } from "./panel.ts"

function PlaceCode({ place }: { place: CodePlace }) {
  const holder = useRef<HTMLElement>(null)
  const { text, from, to } = shownLine(place)
  const language = describePath(place.path)?.name ?? null
  useLayoutEffect(
    () =>
      drawWhenLoaded(() => {
        const code = holder.current
        if (!code) return
        code.replaceChildren(codeFragment(text, language))
        markRange(code, from, to)
      }),
    [text, from, to, language],
  )
  return <code ref={holder} className="code-place-code" />
}

export function CodePlacesView({ places, stream }: { places: readonly CodePlace[]; stream: string }) {
  const openBeside = useContext(OpenBeside)
  return (
    <div className="code-places">
      {placeGroups(places, home).map((group) => (
        <section key={group.path} className="code-places-file" aria-label={group.name}>
          <h4 className="code-places-head" {...tip(group.path)}>
            <span className="code-places-name">{group.name}</span>
            <span className="code-places-folder">{group.folder}</span>
          </h4>
          <ul className="code-places-list">
            {group.places.map((place) => (
              <li key={`${place.line}:${place.column}`}>
                <button
                  type="button"
                  className="code-place"
                  aria-label={`${group.name} line ${place.line}: ${place.text.trim()}`}
                  onClick={(event) =>
                    openBeside(place.path, stream, { line: place.line, owned: true, other: event.metaKey })
                  }
                >
                  <span className="code-place-line">{place.line}</span>
                  <PlaceCode place={place} />
                </button>
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  )
}
