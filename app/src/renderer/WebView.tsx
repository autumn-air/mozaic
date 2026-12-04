import { useAtomSet, useAtomValue } from "@effect/atom-react"
import type { ContextMenuEvent, WebviewTag } from "electron"
import { useEffect, useEffectEvent, useRef, useState } from "react"
import { PageContext, type Selection, type WebPage } from "../generated/mozaic_ui.ts"
import { WEB_SESSION } from "../main/web.ts"
import { settingValuesAtom, textMenuAtom } from "./atoms.ts"
import { pageText, webPage, windowZoom } from "./bridge.ts"
import type { Connection } from "./connection.ts"
import { useDescribes } from "./described.ts"
import { ChevronLeftIcon, ChevronRightIcon, ReloadIcon } from "./icons.tsx"
import { useSelectionMenu } from "./Selections.tsx"
import { pageSelection, trimmedText } from "./selections.ts"
import { named } from "./settingRows.ts"
import { choiceItems, editItems, type Item, pageMenuAt, separated } from "./textMenu.ts"

declare global {
  interface HTMLElementTagNameMap {
    webview: WebviewTag
  }
}

type Moves = { readonly at: string; readonly back: boolean; readonly forward: boolean }

type Props = { connection: Connection; stream: string; pkg: string; page: WebPage }

const webview = (url: string) => {
  const shown = document.createElement("webview")
  shown.setAttribute("allowpopups", "")
  shown.setAttribute("partition", WEB_SESSION)
  shown.className = "web-view"
  shown.src = url
  return shown
}

const movesOf = (shown: WebviewTag, link: string): readonly Item[] => [
  { kind: "action", label: "Back", run: () => shown.goBack(), enabled: shown.canGoBack() },
  { kind: "action", label: "Forward", run: () => shown.goForward(), enabled: shown.canGoForward() },
  { kind: "action", label: "Reload", run: () => shown.reload() },
  ...(link === ""
    ? []
    : [{ kind: "action", label: "Copy link", run: () => navigator.clipboard.writeText(link) } as const]),
]

export function WebView({ connection, stream, pkg, page }: Props) {
  const frame = useRef<HTMLDivElement>(null)
  const [shown] = useState(() => webview(page.url))
  const [attached, setAttached] = useState(false)
  const [moves, setMoves] = useState<Moves>({ at: page.url, back: false, forward: false })
  const setMenu = useAtomSet(textMenuAtom)
  const actionsFor = useSelectionMenu(connection)
  const context = named(PageContext, useAtomValue(settingValuesAtom(pkg)), page.context, "titleAndUrl")

  const pageAt = async (text: string): Promise<Selection> => {
    const url = shown.getURL()
    const title = shown.getTitle()
    if (text !== "" || context === "titleAndUrl") return pageSelection(stream, pkg, url, title, text)
    const visible = await pageText(shown.getWebContentsId()).catch(() => "")
    return pageSelection(stream, pkg, url, title, trimmedText(visible))
  }

  useDescribes(stream, () => pageAt(""))

  const offer = useEffectEvent(async ({ params }: ContextMenuEvent) => {
    const at = pageMenuAt(params, windowZoom())
    const editing = params.isEditable || params.selectionText !== ""
    const selection = await pageAt(params.selectionText)
    const offered = separated("actions", choiceItems(actionsFor(selection, at)))
    const { canCut, canCopy, canPaste, canSelectAll } = params.editFlags
    const items = editing
      ? [...editItems({ cut: canCut, copy: canCopy, paste: canPaste, selectAll: canSelectAll }), ...offered]
      : [...movesOf(shown, params.linkURL), ...offered]
    setMenu({ at, label: "Page", items, edit: (edit) => shown[edit]() })
  })

  useEffect(() => {
    const attach = () => setAttached(true)
    const moved = () => setMoves({ at: shown.getURL(), back: shown.canGoBack(), forward: shown.canGoForward() })
    const menu = (event: ContextMenuEvent) => void offer(event)
    shown.addEventListener("did-attach", attach)
    shown.addEventListener("did-navigate", moved)
    shown.addEventListener("did-navigate-in-page", moved)
    shown.addEventListener("context-menu", menu)
    frame.current?.append(shown)
    return () => {
      shown.removeEventListener("did-attach", attach)
      shown.removeEventListener("did-navigate", moved)
      shown.removeEventListener("did-navigate-in-page", moved)
      shown.removeEventListener("context-menu", menu)
      shown.remove()
    }
  }, [shown])
  useEffect(() => {
    if (shown.getAttribute("src") !== page.url) shown.src = page.url
  }, [shown, page.url])
  useEffect(() => {
    if (attached) webPage(shown.getWebContentsId(), page.outside)
  }, [shown, attached, page.outside])
  return (
    <div className="web-page">
      <div className="web-bar">
        <button
          type="button"
          className="web-step"
          aria-label="Back"
          data-back
          disabled={!moves.back}
          onClick={() => shown.goBack()}
        >
          <ChevronLeftIcon />
        </button>
        <button
          type="button"
          className="web-step"
          aria-label="Forward"
          data-forward
          disabled={!moves.forward}
          onClick={() => shown.goForward()}
        >
          <ChevronRightIcon />
        </button>
        <button type="button" className="web-step" aria-label="Reload" onClick={() => shown.reload()}>
          <ReloadIcon />
        </button>
        <span className="web-address" title={moves.at}>
          {moves.at}
        </span>
        <button type="button" className="btn sm ghost" onClick={() => window.open(moves.at)}>
          Open in browser
        </button>
      </div>
      <div ref={frame} className="web-frame" />
    </div>
  )
}
