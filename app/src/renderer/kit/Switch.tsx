type Props = {
  label: string
  on: boolean
  onChange: (on: boolean) => void
  disabled?: boolean
}

export function Switch({ label, on, onChange, disabled = false }: Props) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      className="toggle"
      onClick={() => onChange(!on)}
    >
      <span className="knob" aria-hidden="true" />
    </button>
  )
}
