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
  scratchAtom,
  workspacesAtom,
} from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { welcomeApp } from "./features.ts"
import { focusFront } from "./focus.ts"
import { useHeld } from "./held.ts"
import { CATALOG_SHOW } from "./hosts.ts"
import { TERMINAL } from "./kinds.ts"
import { requested } from "./requests.ts"
import { EXTENSIONS_PAGES, GROUPS, type Showing, stepsIn } from "./welcome.ts"

const CLAUDE = "@"

const useTerminal = () => {
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const opened = useHeld(useAtomValue(openedAtom))
  const current = opened && "value" in opened ? opened.value : null
  const workspace = workspaces.find(({ workspace }) => workspace === current)
  return workspace?.panels.find(({ kind }) => kind === TERMINAL)?.panel
}

const useExtensions = () => {
  const app = welcomeApp(useAtomValue(featuresAtom))
  const sections = useAtomValue(offeredSectionsAtom)
  return sections.find((section) => appKey(section) === app)
}

const useShowMe = (connection: Connection) => {
  const registry = useContext(RegistryContext)
  const terminal = useTerminal()
  const extensions = useExtensions()
  const want = useAtomSet(appWantedAtom)
  const claude = useAtomValue(inputModesAtom).some(({ value }) => value.prefix === CLAUDE)
  const inTerminal = (composer: ComposerState) =>
    terminal === undefined
      ? undefined
      : () => {
          registry.set(composerAtom(terminal), composer)
          registry.set(revealAtom, { panel: terminal, tab: false })
          setTimeout(focusFront, 50)
        }
  const onPage = (page: string) =>
    extensions &&
    (() => {
      want(appKey(extensions))
      requested({ connection, stream: extensions.pkg }, CATALOG_SHOW, JSON.stringify({ pkg: page }))
    })
  const shows: { readonly [show in Showing]: (() => void) | undefined } = {
    terminal: inTerminal({ mode: "shell" }),
    claude: claude ? inTerminal({ mode: "field", prefix: CLAUDE }) : undefined,
    palette: () => registry.set(scratchAtom, { stage: "picking" }),
    extension: onPage(EXTENSIONS_PAGES.extension),
    customize: onPage(EXTENSIONS_PAGES.customize),
    new: onPage(EXTENSIONS_PAGES.new),
  }
  return shows
}

export function WelcomeApp({ connection }: { connection: Connection }) {
  const shows = useShowMe(connection)
  return (
    <div className="welcome">
      {GROUPS.map((group) => (
        <section key={group} className="welcome-group">
          <h3 className="welcome-heading">{group}</h3>
          <ol className="welcome-steps">
            {stepsIn(group).map(({ title, how, show }) => {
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
        </section>
      ))}
    </div>
  )
}
