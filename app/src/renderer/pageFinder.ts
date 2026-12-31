import { type Findable, type Found, findQuery } from "./find.ts"

export type FoundInPage = Event & {
  readonly result: {
    readonly requestId: number
    readonly activeMatchOrdinal?: number
    readonly matches?: number
    readonly finalUpdate?: boolean
  }
}

export type PageView = {
  readonly findInPage: (
    text: string,
    options: { readonly forward: boolean; readonly findNext: boolean; readonly matchCase: boolean },
  ) => number
  readonly stopFindInPage: (action: "clearSelection") => void
  readonly addEventListener: (type: "found-in-page", listener: (event: FoundInPage) => void) => void
  readonly removeEventListener: (type: "found-in-page", listener: (event: FoundInPage) => void) => void
  readonly executeJavaScript: (code: string) => Promise<unknown>
  readonly focus: () => void
}

const SELECTED = "String(getSelection())"
const LONGEST_PICKED = 200

const counted = ({ matches = 0, activeMatchOrdinal = 0 }: FoundInPage["result"]): Found => ({
  count: matches,
  at: matches > 0 && activeMatchOrdinal > 0 ? activeMatchOrdinal - 1 : null,
})

export const pageFinder = (view: PageView): Findable => {
  let asked: { readonly query: string; readonly matchCase: boolean } | null = null
  let request: number | null = null
  let report: (found: Found) => void = () => {}
  const found = ({ result }: FoundInPage) => {
    if (result.requestId === request && result.finalUpdate !== false) report(counted(result))
  }
  view.addEventListener("found-in-page", found)
  const stop = () => {
    if (asked !== null) view.stopFindInPage("clearSelection")
    asked = null
    request = null
  }
  return {
    find: (query, matchCase) => {
      if (query === "") {
        stop()
        return 0
      }
      asked = { query, matchCase }
      request = view.findInPage(query, { matchCase, forward: true, findNext: true })
      return null
    },
    show: () => {},
    step: (by) => {
      if (asked === null) return
      request = view.findInPage(asked.query, { matchCase: asked.matchCase, forward: by > 0, findNext: false })
    },
    reports: (listener) => {
      report = listener
    },
    clear: stop,
    selected: () =>
      view
        .executeJavaScript(SELECTED)
        .then((picked) => (typeof picked === "string" ? findQuery(picked).slice(0, LONGEST_PICKED) : ""))
        .catch(() => ""),
    focus: () => view.focus(),
  }
}
