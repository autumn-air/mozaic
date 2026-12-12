import type { WebviewTag } from "electron"
import { MAX_SCALE, MIN_SCALE, resized, type TextSizeCommand } from "./textSize.ts"

export type Storing = Pick<Storage, "getItem" | "setItem">

const STORED = "mozaic-page-zoom"

export const siteOf = (url: string): string | null => {
  try {
    const { protocol, host } = new URL(url)
    return (protocol === "http:" || protocol === "https:") && host !== "" ? host : null
  } catch {
    return null
  }
}

const isFactor = (value: unknown): value is number =>
  typeof value === "number" && Number.isFinite(value) && value >= MIN_SCALE && value <= MAX_SCALE && value !== 1

export const factorsFrom = (stored: string | null): Readonly<Record<string, number>> => {
  try {
    const value: unknown = stored === null ? null : JSON.parse(stored)
    if (typeof value !== "object" || value === null || Array.isArray(value)) return {}
    return Object.fromEntries(Object.entries(value).filter(([, factor]) => isFactor(factor)))
  } catch {
    return {}
  }
}

export const pageZoom = (storage: Storing) => ({
  recall: (site: string) => factorsFrom(storage.getItem(STORED))[site] ?? 1,
  remember: (site: string, factor: number) => {
    const { [site]: _, ...others } = factorsFrom(storage.getItem(STORED))
    storage.setItem(STORED, JSON.stringify(factor === 1 ? others : { ...others, [site]: factor }))
  },
})

const sites = () => pageZoom(localStorage)

export const applyZoom = (page: WebviewTag) => {
  const site = siteOf(page.getURL())
  if (site !== null) page.setZoomFactor(sites().recall(site))
}

export const zoomPage = (page: WebviewTag, command: TextSizeCommand) => {
  const site = siteOf(page.getURL())
  if (site === null) return
  const factor = resized(sites().recall(site), command)
  sites().remember(site, factor)
  page.setZoomFactor(factor)
}
