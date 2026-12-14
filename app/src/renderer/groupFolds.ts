import { type PanelMemory, panelMemory } from "./panelMemory.ts"

export const groupFolds: PanelMemory = panelMemory(localStorage, "mozaic-group-folds")

addEventListener("pagehide", groupFolds.flush)

addEventListener("beforeunload", groupFolds.flush)
