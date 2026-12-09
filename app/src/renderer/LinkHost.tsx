import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useEffect, useEffectEvent, useState } from "react"
import { linkOpeningAtom, linkWantedAtom } from "./atoms.ts"
import type { Anchor } from "./fitted.ts"
import { clickedLink, linkChoice } from "./linkOpening.ts"
import { MenuBox } from "./MenuBox.tsx"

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
    <MenuBox
      label="Open link"
      className="option-menu floating-menu"
      placed={{ below: anchor }}
      focused
      onClose={onClose}
    >
      <button type="button" role="menuitem" className="option-choice" onClick={choose(onMozaic)}>
        <span className="option-name">Open in Mozaic</span>
      </button>
      <button type="button" role="menuitem" className="option-choice" onClick={choose(onBrowser)}>
        <span className="option-name">Open in browser</span>
      </button>
    </MenuBox>
  )
}
