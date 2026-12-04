import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useEffect } from "react"
import { shownThemeAtom, themeChoiceAtom, themesAtom } from "./atoms.ts"
import { applyTheme, chosenTheme } from "./themes.ts"

export const useTheme = () => {
  const themes = useAtomValue(themesAtom)
  const choice = useAtomValue(themeChoiceAtom)
  const setShown = useAtomSet(shownThemeAtom)

  useEffect(() => {
    const dark = matchMedia("(prefers-color-scheme: dark)")
    const show = () => {
      const shown = chosenTheme(themes, choice, dark.matches)
      if (shown) applyTheme(document.documentElement, shown)
      setShown(shown)
    }
    show()
    dark.addEventListener("change", show)
    return () => dark.removeEventListener("change", show)
  }, [themes, choice, setShown])
}
