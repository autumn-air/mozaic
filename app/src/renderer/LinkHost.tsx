import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useEffect, useEffectEvent, useState } from "react"
import { linkOpeningAtom, linkWantedAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import type { Anchor } from "./fitted.ts"
import { Menu, MenuItem } from "./kit/Menu.tsx"
import { clickedLink, type LinkChoice, linkChoice } from "./linkOpening.ts"
import { mayOpen } from "./sketchLinks.ts"

type Asking = { readonly url: string; readonly beside: string | null; readonly anchor: Anchor }

export function LinkHost({ connection }: { connection: Connection }) {
  const setting = useAtomValue(linkOpeningAtom)
  const wantLink = useAtomSet(linkWantedAtom)
  const [asking, setAsking] = useState<Asking | null>(null)

  const inMozaic = ({ url, beside }: Asking) => wantLink({ url, beside })
  const inBrowser = ({ url }: Asking) => window.open(url)

  const opened = (link: Asking, choice: LinkChoice) => {
    if (choice === "browser") inBrowser(link)
    else if (choice === "mozaic") inMozaic(link)
    else setAsking(link)
  }

  const clicked = useEffectEvent((event: MouseEvent) => {
    const found = clickedLink(event.target)
    if (!found) return
    const modified = event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey
    const gate = event.button === 2 ? null : found.gate
    if (modified && gate === null) return
    const choice = modified ? "browser" : linkChoice(found.url, setting)
    if (gate === null && choice === "browser") return
    event.preventDefault()
    event.stopPropagation()
    const { left, top, bottom } = found.link.getBoundingClientRect()
    const link = { url: found.url, beside: found.beside, anchor: { left, top, bottom } }
    if (gate === null) opened(link, choice)
    else mayOpen({ connection, stream: gate }, link.url).then((allowed) => allowed && opened(link, choice))
  })

  useEffect(() => {
    addEventListener("click", clicked, true)
    addEventListener("auxclick", clicked, true)
    return () => {
      removeEventListener("click", clicked, true)
      removeEventListener("auxclick", clicked, true)
    }
  }, [])

  if (!asking) return null
  return (
    <LinkAsk
      anchor={asking.anchor}
      onMozaic={() => inMozaic(asking)}
      onBrowser={() => inBrowser(asking)}
      onClose={() => setAsking(null)}
    />
  )
}

type AskProps = { anchor: Anchor; onMozaic: () => void; onBrowser: () => void; onClose: () => void }

export function LinkAsk({ anchor, onMozaic, onBrowser, onClose }: AskProps) {
  const choose = (open: () => void) => () => {
    onClose()
    open()
  }
  return (
    <Menu label="Open link" placed={{ below: anchor }} focused onClose={onClose}>
      <MenuItem label="Open in Mozaic" onClick={choose(onMozaic)} />
      <MenuItem label="Open in browser" onClick={choose(onBrowser)} />
    </Menu>
  )
}
