import { createContext, type ReactNode } from "react"
import type { Action } from "../generated/mozaic_ui.ts"

export const ActionNotes = createContext<(actions: readonly Action[]) => ReactNode>(() => null)
