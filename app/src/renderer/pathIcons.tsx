import { renderToStaticMarkup } from "react-dom/server"
import { PathIcon } from "./fileIcons.tsx"
import { codeSpot, linkedText } from "./files.ts"
import { home } from "./home.ts"

type Shown = { readonly links: boolean; readonly codePaths: boolean }

const iconBefore = (element: Element, path: string) => {
  const holder = element.ownerDocument.createElement("template")
  holder.innerHTML = renderToStaticMarkup(<PathIcon path={path} />)
  element.before(holder.content)
}

export const withPathIcons = (holder: ParentNode, { links, codePaths }: Shown) => {
  if (links)
    for (const link of holder.querySelectorAll("a[href]")) {
      const path = linkedText(link.getAttribute("href") ?? "")
      if (path) iconBefore(link, path)
    }
  if (codePaths)
    for (const code of holder.querySelectorAll("code.path")) {
      const spot = codeSpot(code.textContent ?? "", home)
      if (spot) iconBefore(code, spot.path)
    }
}
