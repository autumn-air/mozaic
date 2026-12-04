import { useAtomValue } from "@effect/atom-react"
import { useContext, useEffect, useEffectEvent, useLayoutEffect, useRef } from "react"
import type { Code, Prose, Table } from "../generated/mozaic_ui.ts"
import { lookAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { codePath, linkedPath } from "./files.ts"
import { home } from "./home.ts"
import { drawWhenLoaded } from "./languages.ts"
import { codeFragment, markdown } from "./markdown.ts"
import { OpenBeside } from "./panel.ts"
import { useStreamed } from "./streaming.ts"

export function MarkdownView({ text }: { text: string }) {
  const holder = useRef<HTMLDivElement>(null)

  useLayoutEffect(() => drawWhenLoaded(() => holder.current?.replaceChildren(markdown(text, null, "quiet"))), [text])

  useEffect(() => {
    const shown = holder.current
    const follow = (event: MouseEvent) => {
      const link = event.target instanceof Element ? event.target.closest("a[href]") : null
      if (!link) return
      event.preventDefault()
      window.open(link.getAttribute("href") ?? "")
    }
    shown?.addEventListener("click", follow)
    return () => shown?.removeEventListener("click", follow)
  }, [])

  return <div ref={holder} className="markdown kit-markdown" />
}

export function CodeView({ code }: { code: Code }) {
  const holder = useRef<HTMLElement>(null)
  useLayoutEffect(
    () => drawWhenLoaded(() => holder.current?.replaceChildren(codeFragment(code.text, code.language))),
    [code.text, code.language],
  )
  return (
    <pre className="kit-code">
      <code ref={holder} />
    </pre>
  )
}

export function TableView({ table }: { table: Table }) {
  const cell = (value: string, at: number) => {
    const key = `${at}:${value}`
    return <td key={key}>{value}</td>
  }
  return (
    <div className="kit-table-frame">
      <table className="kit-table">
        <thead>
          <tr>
            {table.columns.map((column, at) => {
              const key = `${at}:${column}`
              return (
                <th key={key} scope="col">
                  {column}
                </th>
              )
            })}
          </tr>
        </thead>
        <tbody>
          {table.rows.map((row, line) => {
            const key = `${line}:${row[0] ?? ""}`
            return <tr key={key}>{row.map(cell)}</tr>
          })}
        </tbody>
      </table>
    </div>
  )
}

type ProseProps = { connection: Connection; stream: string; pkg: string; prose: Prose }

export function ProseView({ connection, stream, pkg, prose }: ProseProps) {
  const holder = useRef<HTMLDivElement>(null)
  const openBeside = useContext(OpenBeside)
  const { codeColors, openFiles } = useAtomValue(lookAtom)
  const { folder } = prose
  const text = prose.text + useStreamed(connection, stream, pkg, prose.streaming)
  useLayoutEffect(
    () => drawWhenLoaded(() => holder.current?.replaceChildren(markdown(text, prose.language, codeColors))),
    [text, prose.language, codeColors],
  )

  const follow = useEffectEvent((event: MouseEvent) => {
    if (!(event.target instanceof Element)) return
    const link = event.target.closest("a[href]")
    const href = link?.getAttribute("href") ?? ""
    const linked = link && openFiles.markdownLinks ? linkedPath(href, folder ?? "/") : null
    const code = openFiles.codePaths ? event.target.closest("code.path") : null
    const spot = linked ? { path: linked, line: null } : code && codePath(code.textContent ?? "", folder ?? "/", home)
    if (spot) {
      event.preventDefault()
      openBeside(spot.path, stream, { line: spot.line, second: event.metaKey })
    } else if (link) {
      event.preventDefault()
      window.open(href)
    }
  })

  useEffect(() => {
    const held = holder.current
    if (!held) return
    held.addEventListener("click", follow)
    return () => held.removeEventListener("click", follow)
  }, [])

  return (
    <div
      ref={holder}
      className={`agent-text markdown code-${codeColors}`}
      data-paths={openFiles.codePaths || undefined}
    />
  )
}
