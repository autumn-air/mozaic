import { useSyncExternalStore } from "react"
import type { PanelMemory } from "./panelMemory.ts"

export const useFoldChoices = (memory: PanelMemory, panel: string) => {
  const noted = useSyncExternalStore(memory.subscribe, () => JSON.stringify(memory.recall(panel).choices ?? {}))
  const chosen: Readonly<Record<string, boolean>> = JSON.parse(noted)
  return {
    chosen: (key: string): boolean | undefined => chosen[key],
    choose: (key: string, open: boolean) => memory.remember(panel, { choices: { [key]: open } }),
  }
}
