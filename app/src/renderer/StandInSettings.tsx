import { Button } from "./kit/Button.tsx"
import { Field, Input } from "./kit/Field.tsx"
import { Switch } from "./kit/Switch.tsx"
import { PROTOTYPE, type StandIns } from "./standIns.ts"

type Row = StandIns["settings"][number]

const nothing = () => {}

function Control({ row }: { row: Row }) {
  const value = row.value ?? ""
  switch (row.kind) {
    case "toggle":
      return <Switch label={row.label} on={value === "true"} onChange={nothing} disabled />
    case "choice":
      return (
        <Button emphasis="quiet" size="small" disabled aria-label={row.label}>
          {value || row.options[0] || ""}
          <span aria-hidden="true">▾</span>
        </Button>
      )
    case "number":
      return <Input type="number" value={value} aria-label={row.label} disabled readOnly />
    case "text":
      return <Input type="text" value={value} aria-label={row.label} disabled readOnly />
    default:
      return <span className="stand-in-value">{value}</span>
  }
}

export function StandInSettings({ standIns }: { standIns: StandIns }) {
  return (
    <section className="settings-extension stand-in-settings" aria-label={standIns.title}>
      <header className="settings-extension-head">
        <h4>{standIns.title}</h4>
        <p className="setting-doc">{PROTOTYPE} · stand-in settings. They are saved nowhere.</p>
      </header>
      <div className="settings-section">
        {standIns.settings.map((row) => (
          <Field key={row.label} label={row.label} hint={row.detail ?? undefined} layout="row" className="setting">
            <Control row={row} />
          </Field>
        ))}
      </div>
    </section>
  )
}
