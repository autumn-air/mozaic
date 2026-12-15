import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useEffect } from "react"
import { contrastChoiceAtom, shownThemeAtom, themeChoiceAtom, themesAtom } from "./atoms.ts"
import { CONTRAST_QUERY, higherContrast } from "./contrast.ts"
import { applyTheme, chosenTheme } from "./themes.ts"

export const useTheme = () => {
  const themes = useAtomValue(themesAtom)
  const choice = useAtomValue(themeChoiceAtom)
  const contrast = useAtomValue(contrastChoiceAtom)
  const setShown = useAtomSet(shownThemeAtom)

  useEffect(() => {
    const dark = matchMedia("(prefers-color-scheme: dark)")
    const more = matchMedia(CONTRAST_QUERY)
    const show = () => {
      const shown = chosenTheme(themes, choice, dark.matches)
      if (shown) applyTheme(document.documentElement, shown, higherContrast(contrast, more.matches))
      setShown(shown)
    }
    show()
    dark.addEventListener("change", show)
    more.addEventListener("change", show)
    return () => {
      dark.removeEventListener("change", show)
      more.removeEventListener("change", show)
    }
  }, [themes, choice, contrast, setShown])
}
