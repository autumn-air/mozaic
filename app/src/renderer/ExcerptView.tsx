import { useContext, useLayoutEffect, useRef } from "react"
import type { Excerpt } from "../generated/mozaic_ui.ts"
import { excerptLines, placeOf } from "./codePlaces.ts"
import { home } from "./home.ts"
import { tip } from "./kit/tip.ts"
import { describePath, drawWhenLoaded } from "./languages.ts"
import { codeFragment } from "./markdown.ts"
import { OpenBeside } from "./panel.ts"

export function ExcerptView({ excerpt, stream }: { excerpt: Excerpt; stream: string }) {
  const openBeside = useContext(OpenBeside)
  const holder = useRef<HTMLElement>(null)
  const { path, firstLine, code, says } = excerpt
  const language = excerpt.language ?? describePath(path)?.name ?? null
  const { name, folder } = placeOf(path, home)
  useLayoutEffect(
    () => drawWhenLoaded(() => holder.current?.replaceChildren(codeFragment(code, language))),
    [code, language],
  )
  return (
    <figure className="kit-excerpt">
      {says !== null && <figcaption className="kit-excerpt-says">{says}</figcaption>}
      <button
        type="button"
        className="kit-excerpt-head"
        aria-label={`Open ${name} at line ${firstLine}`}
        {...tip(path)}
        onClick={(event) => openBeside(path, stream, { line: firstLine, owned: true, other: event.metaKey })}
      >
        <span className="kit-excerpt-name">{name}</span>
        <span className="kit-excerpt-folder">{folder}</span>
      </button>
      <div className="kit-excerpt-body">
        <span className="kit-excerpt-lines" aria-hidden="true">
          {excerptLines(code, firstLine).join("\n")}
        </span>
        <pre className="kit-excerpt-code">
          <code ref={holder} />
        </pre>
      </div>
    </figure>
  )
}
