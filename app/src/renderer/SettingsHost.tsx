import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { settingsDialogAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { OPEN_SETTINGS, useMenuCommands } from "./menu.ts"
import type { ArrangedRail } from "./Rail.tsx"
import { SettingsScreen } from "./SettingsScreen.tsx"
import type { Described } from "./settingsPage.ts"

type HostProps = { connection: Connection; rail: ArrangedRail; catalog: Described }

export function SettingsHost({ connection, rail, catalog }: HostProps) {
  const place = useAtomValue(settingsDialogAtom)
  const setPlace = useAtomSet(settingsDialogAtom)

  useMenuCommands((command) => {
    if (command === OPEN_SETTINGS) setPlace({})
  })

  if (place === null) return null
  return (
    <SettingsScreen
      connection={connection}
      place={place}
      rail={rail}
      catalog={catalog}
      onClose={() => setPlace(null)}
    />
  )
}
