import { hoverTooltip, type Tooltip } from "@codemirror/view"
import { type LanguageHelp, type Spot, spotAt } from "./languageHelp.ts"
import { markdown } from "./markdown.ts"

export type Helper = () => LanguageHelp | null

const cardOf = (text: string, bracketsByDepth: boolean) => {
  const card = document.createElement("div")
  card.className = "hover-card markdown"
  card.append(markdown(text, null, "full", bracketsByDepth))
  return card
}

export const hoverCards = (helper: Helper, bracketsByDepth: () => boolean) =>
  hoverTooltip(
    async (view, at): Promise<Tooltip | null> => {
      const help = helper()
      if (help === null) return null
      const spot: Spot = spotAt(view.state.doc, at)
      const text = await help.hover(spot).catch(() => null)
      if (text === null) return null
      return { pos: at, above: true, create: () => ({ dom: cardOf(text, bracketsByDepth()) }) }
    },
    { hideOnChange: true },
  )
