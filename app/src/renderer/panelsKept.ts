import { useAtomValue } from "@effect/atom-react"
import { useSyncExternalStore } from "react"
import { kindTextsAtom, panelKindsAtom } from "./atoms.ts"
import { panelMemory } from "./panelMemory.ts"
import { sizeKindOf } from "./panelSizing.ts"

export const kept = panelMemory(sessionStorage)

addEventListener("pagehide", kept.flush)

addEventListener("beforeunload", kept.flush)

export const listKey = (workspace: string) => `list:${workspace}`

export const useOwnTextScale = (panel: string) =>
  useSyncExternalStore(kept.subscribe, () => kept.recall(panel).scale ?? 1)

export const useTextScale = (panel: string) => {
  const own = useOwnTextScale(panel)
  const kind = useAtomValue(panelKindsAtom).get(panel)
  const texts = useAtomValue(kindTextsAtom)
  return kind === undefined ? own : Math.round(own * texts[sizeKindOf(kind)] * 100) / 100
}
