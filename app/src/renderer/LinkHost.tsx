import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useEffect, useEffectEvent, useState } from "react"
import { linkOpeningAtom, linkWantedAtom } from "./atoms.ts"
import type { Anchor } from "./fitted.ts"
import { Menu, MenuItem } from "./kit/Menu.tsx"
import { clickedLink, linkChoice } from "./linkOpening.ts"

type Asking = { readonly url: string; readonly beside: string | null; readonly anchor: Anchor }

export function LinkHost() {
  const setting = useAtomValue(linkOpeningAtom)
  const wantLink = useAtomSet(linkWantedAtom)
  const [asking, setAsking] = useState<Asking | null>(null)

  const inMozaic = ({ url, beside }: Asking) => wantLink({ url, beside })
  const inBrowser = ({ url }: Asking) => window.open(url)

  const clicked = useEffectEvent((event: MouseEvent) => {
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
    const found = clickedLink(event.target)
    if (!found) return
    const choice = linkChoice(found.url, setting)
    if (choice === "browser") return
    event.preventDefault()
    event.stopPropagation()
    const { left, top, bottom } = found.link.getBoundingClientRect()
    const link = { url: found.url, beside: found.beside, anchor: { left, top, bottom } }
    if (choice === "mozaic") inMozaic(link)
    else setAsking(link)
  })

  useEffect(() => {
    addEventListener("click", clicked, true)
    return () => removeEventListener("click", clicked, true)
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
