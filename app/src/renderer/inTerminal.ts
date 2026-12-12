import { RegistryContext, useAtomValue } from "@effect/atom-react"
import { useContext } from "react"
import {
  type ComposerState,
  composerAtom,
  inputModesAtom,
  listed,
  openedAtom,
  revealAtom,
  unsentAtom,
  workspacesAtom,
} from "./atoms.ts"
import { focusFront } from "./focus.ts"
import { useHeld } from "./held.ts"
import { TERMINAL } from "./kinds.ts"

const useTerminal = () => {
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const opened = useHeld(useAtomValue(openedAtom))
  const current = opened && "value" in opened ? opened.value : null
  const workspace = workspaces.find(({ workspace }) => workspace === current)
  return workspace?.panels.find(({ kind }) => kind === TERMINAL)?.panel
}

export const useInTerminal = () => {
  const registry = useContext(RegistryContext)
  const terminal = useTerminal()
  return (composer: ComposerState, text?: string) =>
    terminal === undefined
      ? undefined
      : () => {
          registry.set(composerAtom(terminal), composer)
          if (text !== undefined) registry.set(unsentAtom(terminal), text)
          registry.set(revealAtom, { panel: terminal, tab: false })
          setTimeout(focusFront, 50)
        }
}

export const AGENT_PREFIX = "@"

export const useAskAgent = () => {
  const inTerminal = useInTerminal()
  const available = useAtomValue(inputModesAtom).some(({ value }) => value.prefix === AGENT_PREFIX)
  return (text?: string) => (available ? inTerminal({ mode: "field", prefix: AGENT_PREFIX }, text) : undefined)
}
