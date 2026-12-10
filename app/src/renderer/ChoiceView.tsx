import type { Choice } from "../generated/mozaic_ui.ts"
import { Dropdown } from "./Dropdown.tsx"
import { Field } from "./kit/Field.tsx"
import { type Chose, useChosen } from "./settled.ts"

export function ChoiceView({ choice, onChoose }: { choice: Choice; onChoose: Chose }) {
  const [chosen, choose] = useChosen(choice.chosen, onChoose)
  const picked = choice.options.find(({ value }) => value === chosen)
  return (
    <Field label={choice.label} layout="inline">
      <Dropdown
        label={choice.label}
        current={chosen}
        choices={choice.options.map(({ value, label }) => ({ value, name: label, description: null, group: null }))}
        emphasis="secondary"
        className="choice-pick"
        onChoose={choose}
      >
        {picked?.label ?? chosen}
      </Dropdown>
    </Field>
  )
}
