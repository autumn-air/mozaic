import { type ReactNode, useState } from "react"
import type { Pages } from "../generated/mozaic_ui.ts"
import { PagedForm } from "./FormView.tsx"
import { ChevronLeftIcon, ChevronRightIcon } from "./icons.tsx"
import { opened, placed, turned } from "./pages.ts"

type Props = { pages: Pages; count: number; children: (shown: number) => ReactNode }

export function PagesView({ pages, count, children }: Props) {
  const [shown, setShown] = useState(() => opened(pages, count))
  const title = pages.titles[shown] ?? ""
  const several = count > 1
  const named = [title, several ? placed(shown, count) : ""].filter((part) => part !== "").join(", ")
  return (
    <section className="kit-pages" aria-label={named === "" ? undefined : named}>
      {named !== "" && (
        <div className="kit-pages-head">
          {title !== "" && <span className="kit-pages-title">{title}</span>}
          {several && (
            <>
              <span className="hint">{placed(shown, count)}</span>
              <span className="grow" />
              <button
                type="button"
                className="kit-pages-step"
                aria-label="Previous"
                title="Previous"
                disabled={shown === 0}
                onClick={() => setShown(turned(shown, -1, count))}
              >
                <ChevronLeftIcon />
              </button>
              <button
                type="button"
                className="kit-pages-step"
                aria-label="Next"
                title="Next"
                disabled={shown === count - 1}
                onClick={() => setShown(turned(shown, 1, count))}
              >
                <ChevronRightIcon />
              </button>
            </>
          )}
        </div>
      )}
      <PagedForm.Provider value={{ onSent: () => setShown(opened(pages, count)), onCancel: null }}>
        {children(shown)}
      </PagedForm.Provider>
    </section>
  )
}
