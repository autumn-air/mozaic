import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useContext } from "react"
import type { Density } from "../generated/mozaic_ui.ts"
import { densityAtom } from "./atoms.ts"
import { TerminalTuned } from "./terminalTuning.ts"

export const densities: readonly { value: Density; name: string; description: string }[] = [
  { value: "detailed", name: "Detailed", description: "Blocks with badges and chapters" },
  { value: "compact", name: "Compact", description: "Lighter blocks" },
  { value: "raw", name: "Raw", description: "Like a plain terminal" },
]

export const useDensity = (stream: string): Density => {
  const chosen = useAtomValue(densityAtom(stream))
  const { density } = useContext(TerminalTuned)
  return chosen ?? density
}

export const useSetDensity = (stream: string) => useAtomSet(densityAtom(stream))
