import { type InputHTMLAttributes, type ReactNode, type Ref, useId } from "react"

export type FieldLayout = "stacked" | "row" | "inline"

export type FieldControl = {
  readonly id: string
  readonly "aria-describedby"?: string
  readonly "aria-invalid"?: true
}

type Props = {
  label: ReactNode
  hint?: ReactNode
  problem?: string | null
  layout?: FieldLayout
  group?: boolean
  className?: string
  children: ReactNode | ((control: FieldControl) => ReactNode)
}

const joined = (...parts: readonly (string | false | null | undefined)[]) => parts.filter(Boolean).join(" ")

const shown = (node: ReactNode) => node != null && node !== false && node !== ""

const described = (...ids: readonly (string | null)[]) => joined(...ids) || undefined

const controlOf = (id: string, describedBy: string | undefined, invalid: boolean): FieldControl => ({
  id,
  ...(describedBy === undefined ? {} : { "aria-describedby": describedBy }),
  ...(invalid ? { "aria-invalid": true } : {}),
})

const groupOf = (labelId: string, describedBy: string | undefined) => ({
  role: "group",
  "aria-labelledby": labelId,
  "aria-describedby": describedBy,
})

export function Field({ label, hint, problem, layout = "stacked", group = false, className, children }: Props) {
  const id = useId()
  const labelId = `${id}-label`
  const hintId = shown(hint) ? `${id}-hint` : null
  const problemId = shown(problem) ? `${id}-problem` : null
  const describedBy = described(hintId, problemId)
  const labels = typeof children === "function"
  const grouped = !labels && group
  return (
    <div className={joined("kit-field", layout, className)} {...(grouped ? groupOf(labelId, describedBy) : {})}>
      <div className="kit-field-text">
        {labels ? (
          <label id={labelId} className="kit-field-label" htmlFor={id}>
            {label}
          </label>
        ) : (
          <span id={labelId} className="kit-field-label" aria-hidden={grouped ? undefined : true}>
            {label}
          </span>
        )}
        {hintId !== null && (
          <span id={hintId} className="kit-field-hint">
            {hint}
          </span>
        )}
      </div>
      <div className="kit-field-control">
        {labels ? children(controlOf(id, describedBy, problemId !== null)) : children}
      </div>
      {problemId !== null && (
        <span id={problemId} className="kit-field-problem">
          {problem}
        </span>
      )}
    </div>
  )
}

export type InputSize = "short" | "regular" | "wide" | "fill"

export const inputClass = (size: InputSize = "regular", code = false, className?: string) =>
  joined("kit-input", size, code && "code", className)

type InputProps = Omit<InputHTMLAttributes<HTMLInputElement>, "size"> & {
  size?: InputSize
  code?: boolean
  ref?: Ref<HTMLInputElement>
}

export function Input({ size, code = false, className, ref, ...rest }: InputProps) {
  return <input ref={ref} className={inputClass(size, code, className)} {...rest} />
}
