type Props = {
  label: string
  on: boolean
  onChange: (on: boolean) => void
}

export function Switch({ label, on, onChange }: Props) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      className="toggle"
      onClick={() => onChange(!on)}
    >
      <span className="knob" aria-hidden="true" />
    </button>
  )
}
