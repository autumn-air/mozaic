import { createContext } from "react"
import type { Workspace } from "../generated/mozaic_workspace.ts"
import type { ReferencesAnswer } from "./languageHelp.ts"

export const Focused = createContext(true)

export const Zoom = createContext(1)

export const Here = createContext<Workspace | null>(null)

export type Opening = {
  readonly line?: number | null
  readonly second?: boolean
  readonly preview?: boolean
  readonly owned?: boolean
  readonly answered?: boolean
  readonly other?: boolean
  readonly definition?: boolean
}

export const Travelling = createContext<(panel: string, way: "back" | "forward") => void>(() => {})

export const KeepPreview = createContext<(panel: string) => void>(() => {})

export const OpenBeside = createContext<(path: string, beside: string | null, opening?: Opening) => void>(() => {})

export const ShowReferences = createContext<(found: ReferencesAnswer, beside: string) => void>(() => {})
