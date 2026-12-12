import { useAtomValue } from "@effect/atom-react"
import { keysAtom, kindTextsAtom, panelKindsAtom, textScalesAtom } from "./atoms.ts"
import { panelMemory } from "./panelMemory.ts"
import { sizeKindOf, textScope } from "./panelSizing.ts"

export const kept = panelMemory(sessionStorage)

addEventListener("pagehide", kept.flush)

addEventListener("beforeunload", kept.flush)

export const listKey = (workspace: string) => `list:${workspace}`

export const useTextScope = (panel: string) => {
  const kind = useAtomValue(panelKindsAtom).get(panel)
  const key = useAtomValue(keysAtom).get(panel)
  return textScope(panel, kind, key)
}

export const useOwnTextScale = (panel: string) => useAtomValue(textScalesAtom).get(useTextScope(panel)) ?? 1

export const useTextScale = (panel: string) => {
  const own = useOwnTextScale(panel)
  const kind = useAtomValue(panelKindsAtom).get(panel)
  const texts = useAtomValue(kindTextsAtom)
  return kind === undefined ? own : Math.round(own * texts[sizeKindOf(kind)] * 100) / 100
}
