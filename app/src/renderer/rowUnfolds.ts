import { type PanelMemory, panelMemory } from "./panelMemory.ts"

export const rowUnfolds: PanelMemory = panelMemory(localStorage, "mozaic-row-unfolds")

addEventListener("pagehide", rowUnfolds.flush)

addEventListener("beforeunload", rowUnfolds.flush)
