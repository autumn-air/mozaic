import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { appKey } from "./apps.ts"
import { appWantedAtom, featuresAtom, offeredSectionsAtom, scratchAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { welcomeApp } from "./features.ts"
import { CATALOG_SHOW } from "./hosts.ts"
import { useAskAgent, useInTerminal } from "./inTerminal.ts"
import { Button } from "./kit/Button.tsx"
import { requested } from "./requests.ts"
import { useDescribed, WelcomeQuestions } from "./WelcomeQuestions.tsx"
import { EXTENSIONS_PAGES, GROUPS, type Showing, stepsIn } from "./welcome.ts"

const useExtensions = () => {
  const app = welcomeApp(useAtomValue(featuresAtom))
  const sections = useAtomValue(offeredSectionsAtom)
  return sections.find((section) => appKey(section) === app)
}

const useShowMe = (connection: Connection) => {
  const inTerminal = useInTerminal()
  const askAgent = useAskAgent()
  const picking = useAtomSet(scratchAtom)
  const extensions = useExtensions()
  const want = useAtomSet(appWantedAtom)
  const onPage = (page: string) =>
    extensions &&
    (() => {
      want(appKey(extensions))
      requested({ connection, stream: extensions.pkg }, CATALOG_SHOW, JSON.stringify({ pkg: page }))
    })
  const shows: { readonly [show in Showing]: (() => void) | undefined } = {
    terminal: inTerminal({ mode: "shell" }),
    claude: askAgent(),
    palette: () => picking({ stage: "picking" }),
    extension: onPage(EXTENSIONS_PAGES.extension),
    customize: onPage(EXTENSIONS_PAGES.customize),
    new: onPage(EXTENSIONS_PAGES.new),
  }
  return shows
}

export function WelcomeApp({ connection }: { connection: Connection }) {
  const shows = useShowMe(connection)
  const described = useDescribed(connection)
  const askAgent = useAskAgent()
  const canAsk = askAgent() !== undefined
  return (
    <div className="welcome">
      {GROUPS.map((group) => (
        <section key={group} className="welcome-group">
          <h3 className="welcome-heading">{group}</h3>
          <ol className="welcome-steps">
            {stepsIn(group).map(({ title, how, show, asks }) => {
              const run = show === null ? undefined : shows[show]
              return (
                <li key={title} className="welcome-step">
                  <span className="welcome-text">
                    <span className="whats-new-title">{title}</span>
                    <span className="whats-new-how">{how}</span>
                    {asks && (
                      <WelcomeQuestions
                        connection={connection}
                        described={described}
                        asks={asks}
                        onAsk={canAsk ? (text) => askAgent(text)?.() : undefined}
                      />
                    )}
                  </span>
                  {run && (
                    <Button emphasis="quiet" size="small" aria-label={`Show me: ${title}`} onClick={run}>
                      Show me
                    </Button>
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
