import { useAtomSet, useAtomValue } from "@effect/atom-react"
import type { ContextMenuEvent, WebviewTag } from "electron"
import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from "react"
import { PageContext, type Selection, type WebPage } from "../generated/mozaic_ui.ts"
import { settingValuesAtom, textMenuAtom } from "./atoms.ts"
import { pageFinding, pageText, webPage, windowZoom } from "./bridge.ts"
import type { Connection } from "./connection.ts"
import { useDescribes } from "./described.ts"
import { useFinding } from "./FindBar.tsx"
import { ChevronLeftIcon, ChevronRightIcon, ReloadIcon } from "./icons.tsx"
import { Button } from "./kit/Button.tsx"
import { pageFinder } from "./pageFinder.ts"
import { answered, failure } from "./requests.ts"
import { useSelectionMenu } from "./Selections.tsx"
import { pageSelection, trimmedText } from "./selections.ts"
import { named } from "./settingRows.ts"
import { choiceItems, editItems, type Item, pageMenuAt, separated } from "./textMenu.ts"
import { WebAddress } from "./WebAddress.tsx"
import { keptPage, placeKept, unplaceKept } from "./webPark.ts"
import { keyOf } from "./webPlace.ts"

declare global {
  interface HTMLElementTagNameMap {
    webview: WebviewTag
  }
}

type Moves = { readonly at: string; readonly back: boolean; readonly forward: boolean }

type Props = { connection: Connection; stream: string; pkg: string; page: WebPage; block?: string }

const movesOf = (shown: WebviewTag, link: string): readonly Item[] => [
  { kind: "action", label: "Back", run: () => shown.goBack(), enabled: shown.canGoBack() },
  { kind: "action", label: "Forward", run: () => shown.goForward(), enabled: shown.canGoForward() },
  { kind: "action", label: "Reload", run: () => shown.reload() },
  ...(link === ""
    ? []
    : [{ kind: "action", label: "Copy link", run: () => navigator.clipboard.writeText(link) } as const]),
]

export function WebView({ connection, stream, pkg, page, block }: Props) {
  const frame = useRef<HTMLDivElement>(null)
  const [entry] = useState(() => keptPage(keyOf(stream, block), page.url, page.at))
  const { shown } = entry
  const [attached, setAttached] = useState(entry.attached)
  const [moves, setMoves] = useState<Moves>({ at: page.url, back: false, forward: false })
  const setMenu = useAtomSet(textMenuAtom)
  const actionsFor = useSelectionMenu(connection)
  const settings = useAtomValue(settingValuesAtom(pkg))
  const context = named(PageContext, settings, page.context, "titleAndUrl")

  const pageAt = async (text: string): Promise<Selection> => {
    const url = shown.getURL()
    const title = shown.getTitle()
    if (text !== "" || context === "titleAndUrl") return pageSelection(stream, pkg, url, title, text)
    const visible = await pageText(shown.getWebContentsId()).catch(() => "")
    return pageSelection(stream, pkg, url, title, trimmedText(visible))
  }

  useDescribes(stream, () => pageAt(""))

  useEffect(() => {
    if (!page.follows) return
    entry.tell = (url) =>
      void answered({ connection, stream }, `${pkg}/moved`, JSON.stringify({ url })).catch(() => undefined)
  }, [entry, connection, stream, pkg, page.follows])

  useEffect(() => {
    if (!page.follows || settings === undefined) return
    entry.named = (title) =>
      void answered({ connection, stream }, `${pkg}/titled`, JSON.stringify({ title })).catch(() => undefined)
    entry.naming.again()
  }, [entry, connection, stream, pkg, page.follows, settings])

  const goTo = async (typed: string) => {
    try {
      const url = await answered({ connection, stream }, `${pkg}/go`, JSON.stringify({ url: typed }))
      void shown.loadURL(String(url)).catch(() => undefined)
      return null
    } catch (error) {
      return failure(error)
    }
  }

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

  const finding = useFinding("Find on this page")
  const register = useEffectEvent(finding.register)
  const refind = useEffectEvent(() => finding.refind())
  const pageKeyed = useEffectEvent(({ data, source }: MessageEvent) => {
    const pressed = data?.pageKey
    if (source !== window || !attached || pressed?.id !== shown.getWebContentsId()) return
    shown.blur()
    finding.pressed(pressed.key)
  })

  useEffect(() => {
    if (!attached) return
    register(pageFinder(shown))
    const loaded = () => refind()
    shown.addEventListener("did-finish-load", loaded)
    window.addEventListener("message", pageKeyed)
    return () => {
      shown.removeEventListener("did-finish-load", loaded)
      window.removeEventListener("message", pageKeyed)
      register(null)
    }
  }, [shown, attached])
  useEffect(() => {
    if (!attached || !finding.active) return
    const id = shown.getWebContentsId()
    pageFinding(id, true)
    return () => pageFinding(id, false)
  }, [shown, attached, finding.active])

  useLayoutEffect(() => {
    const slot = frame.current
    if (!slot) return
    placeKept(entry, slot)
    return () => unplaceKept(entry, slot)
  }, [entry])

  useEffect(() => {
    const attach = () => setAttached(true)
    const moved = () => setMoves({ at: shown.getURL(), back: shown.canGoBack(), forward: shown.canGoForward() })
    const menu = (event: ContextMenuEvent) => void offer(event)
    shown.addEventListener("did-attach", attach)
    shown.addEventListener("did-navigate", moved)
    shown.addEventListener("did-finish-load", moved)
    shown.addEventListener("did-navigate-in-page", moved)
    shown.addEventListener("context-menu", menu)
    if (entry.attached) moved()
    return () => {
      shown.removeEventListener("did-attach", attach)
      shown.removeEventListener("did-navigate", moved)
      shown.removeEventListener("did-finish-load", moved)
      shown.removeEventListener("did-navigate-in-page", moved)
      shown.removeEventListener("context-menu", menu)
    }
  }, [entry, shown])
  useEffect(() => {
    if (entry.applied === page.url) return
    entry.applied = page.url
    shown.src = page.url
  }, [entry, shown, page.url])
  useEffect(() => {
    if (attached) webPage(shown.getWebContentsId(), page.outside)
  }, [shown, attached, page.outside])
  return (
    <div className="web-page" onKeyDownCapture={finding.keyed}>
      <div className="web-bar">
        <Button
          emphasis="quiet"
          size="small"
          icon={<ChevronLeftIcon />}
          aria-label="Back"
          data-back
          disabled={!moves.back}
          onClick={() => shown.goBack()}
        />
        <Button
          emphasis="quiet"
          size="small"
          icon={<ChevronRightIcon />}
          aria-label="Forward"
          data-forward
          disabled={!moves.forward}
          onClick={() => shown.goForward()}
        />
        <Button
          emphasis="quiet"
          size="small"
          icon={<ReloadIcon />}
          aria-label="Reload"
          onClick={() => shown.reload()}
        />
        <WebAddress url={moves.at} go={page.follows && attached ? goTo : null} />
        <Button emphasis="quiet" size="small" onClick={() => window.open(moves.at)}>
          Open in browser
        </Button>
      </div>
      {finding.bar}
      <div ref={frame} className="web-frame" />
    </div>
  )
}
