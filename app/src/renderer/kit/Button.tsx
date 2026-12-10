import type { ButtonHTMLAttributes, ReactNode, Ref } from "react"
import { tip } from "./tip.ts"

export type Emphasis = "primary" | "secondary" | "quiet" | "danger"

export type ButtonSize = "regular" | "small"

type Props = Omit<ButtonHTMLAttributes<HTMLButtonElement>, "type"> & {
  emphasis?: Emphasis
  size?: ButtonSize
  icon?: ReactNode
  type?: "button" | "submit"
  ref?: Ref<HTMLButtonElement>
}

const labelled = (children: ReactNode) => children !== undefined && children !== null && children !== false

const buttonClass = (emphasis: Emphasis, size: ButtonSize, iconOnly: boolean, className: string | undefined) =>
  ["kit-button", emphasis, size, iconOnly ? "icon-only" : null, className].filter(Boolean).join(" ")

export function Button({
  emphasis = "secondary",
  size = "regular",
  icon,
  type = "button",
  className,
  title,
  children,
  ref,
  ...rest
}: Props) {
  const iconOnly = icon !== undefined && !labelled(children)
  return (
    <button
      ref={ref}
      type={type}
      className={buttonClass(emphasis, size, iconOnly, className)}
      {...tip(title)}
      {...rest}
    >
      {icon !== undefined && (
        <span className="kit-button-icon" aria-hidden="true">
          {icon}
        </span>
      )}
      {children}
    </button>
  )
}
