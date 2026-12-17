import { type ReactNode, useState } from "react"
import type { Pages } from "../generated/mozaic_ui.ts"
import { PagedForm } from "./FormView.tsx"
import { ChevronLeftIcon, ChevronRightIcon } from "./icons.tsx"
import { Button } from "./kit/Button.tsx"
import { opened, placed, shownAfter, turned } from "./pages.ts"

type Props = { pages: Pages; count: number; children: (shown: number) => ReactNode }

export function PagesView({ pages, count, children }: Props) {
  const [seen, setSeen] = useState(pages.start)
  const [asked, setShown] = useState(() => opened(pages, count))
  const shown = shownAfter(asked, seen, pages, count)
  if (seen !== pages.start) {
    setSeen(pages.start)
    setShown(shown)
  }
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
              <Button
                emphasis="quiet"
                size="small"
                icon={<ChevronLeftIcon />}
                aria-label="Previous"
                title="Previous"
                disabled={shown === 0}
                onClick={() => setShown(turned(shown, -1, count))}
              />
              <Button
                emphasis="quiet"
                size="small"
                icon={<ChevronRightIcon />}
                aria-label="Next"
                title="Next"
                disabled={shown === count - 1}
                onClick={() => setShown(turned(shown, 1, count))}
              />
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
