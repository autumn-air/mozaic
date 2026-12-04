import { RegistryContext, useAtomSet, useAtomValue } from "@effect/atom-react"
import { useContext } from "react"
import { appKey } from "./apps.ts"
import {
  appWantedAtom,
  type ComposerState,
  composerAtom,
  featuresAtom,
  inputModesAtom,
  listed,
  offeredSectionsAtom,
  openedAtom,
  revealAtom,
  SCRATCH,
  scratchAtom,
  settingsDialogAtom,
  workspacesAtom,
} from "./atoms.ts"
import { welcomeApp } from "./features.ts"
import { focusFront } from "./focus.ts"
import { useHeld } from "./held.ts"
import { TERMINAL } from "./kinds.ts"
import { EVERYTHING, type Showing, STEPS } from "./welcome.ts"

const CLAUDE = "@"

const useTerminal = () => {
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const opened = useHeld(useAtomValue(openedAtom))
  const current = opened && "value" in opened ? opened.value : null
  const workspace = workspaces.find(({ workspace }) => workspace === current)
  return workspace?.panels.find(({ kind }) => kind === TERMINAL)?.panel
}

const useShowMe = () => {
  const registry = useContext(RegistryContext)
  const terminal = useTerminal()
  const claude = useAtomValue(inputModesAtom).some(({ value }) => value.prefix === CLAUDE)
  const inTerminal = (composer: ComposerState) =>
    terminal === undefined
      ? undefined
      : () => {
          registry.set(composerAtom(terminal), composer)
          registry.set(revealAtom, { panel: terminal, tab: false })
          setTimeout(focusFront, 50)
        }
  const shows: { readonly [show in Showing]: (() => void) | undefined } = {
    terminal: inTerminal({ mode: "shell" }),
    claude: claude ? inTerminal({ mode: "field", prefix: CLAUDE }) : undefined,
    palette: () => registry.set(scratchAtom, { stage: "picking" }),
    scratch: () => registry.set(scratchAtom, { stage: "picking", from: SCRATCH }),
    settings: () => registry.set(settingsDialogAtom, {}),
  }
  return shows
}

export function WelcomeApp() {
  const shows = useShowMe()
  const want = useAtomSet(appWantedAtom)
  const app = welcomeApp(useAtomValue(featuresAtom))
  const sections = useAtomValue(offeredSectionsAtom)
  const found = sections.find((section) => appKey(section) === app)
  const extensions = found && { key: appKey(found), title: found.title }
  return (
    <div className="welcome">
      <ol className="welcome-steps">
        {STEPS.map(({ title, how, show }) => {
          const run = shows[show]
          return (
            <li key={show} className="welcome-step">
              <span className="welcome-text">
                <span className="whats-new-title">{title}</span>
                <span className="whats-new-how">{how}</span>
              </span>
              {run && (
                <button type="button" className="btn sm ghost" aria-label={`Show me: ${title}`} onClick={run}>
                  Show me
                </button>
              )}
            </li>
          )
        })}
      </ol>
      <div className="welcome-step">
        <span className="welcome-text">
          <span className="whats-new-title">{EVERYTHING.title}</span>
          <span className="whats-new-how">{EVERYTHING.how}</span>
        </span>
        {extensions && (
          <button type="button" className="btn sm" onClick={() => want(extensions.key)}>
            Open {extensions.title}
          </button>
        )}
      </div>
    </div>
  )
}
