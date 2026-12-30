import type { LinkOpening } from "../generated/mozaic_canvas.ts"
import { opensOutside } from "../main/links.ts"

export type LinkChoice = "browser" | "mozaic" | "ask"

const CHOICES: Readonly<Record<LinkOpening, LinkChoice>> = {
  openInBrowser: "browser",
  openInMozaic: "mozaic",
  ask: "ask",
}

export const linkChoice = (url: string, setting: LinkOpening): LinkChoice =>
  opensOutside(url) ? CHOICES[setting] : "browser"

export const clickedLink = (target: EventTarget | null) => {
  const link = target instanceof Element ? target.closest<HTMLAnchorElement>("a[href]") : null
  if (!link) return null
  return {
    url: link.href,
    beside: link.closest("[data-panel]")?.getAttribute("data-panel") ?? null,
    gate: link.closest("[data-gated-links]")?.getAttribute("data-gated-links") ?? null,
    link,
  }
}
