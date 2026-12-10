import type { Choice } from "../generated/mozaic_ui.ts"
import { Tabs } from "./kit/Tabs.tsx"
import { type Chose, useChosen } from "./settled.ts"

export const tabId = (label: string, value: string) => `tab-${label}-${value}`.replaceAll(/\s+/g, "-")

export function TabsView({ tabs, onChoose }: { tabs: Choice; onChoose: Chose }) {
  const [chosen, choose] = useChosen(tabs.chosen, onChoose)
  return (
    <Tabs
      label={tabs.label}
      tabs={tabs.options.map(({ value, label }) => ({ value, label }))}
      chosen={chosen}
      onChoose={choose}
      idOf={(value) => tabId(tabs.label, value)}
    />
  )
}
