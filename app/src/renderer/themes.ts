import { Schema } from "effect"
import { Roles, Theme } from "../generated/mozaic_ui.ts"
import type { OfferedContribution } from "../generated/mozaic_window.ts"
import { strengthened } from "./contrast.ts"

export type ThemeChoice = { readonly theme: string; readonly light: string; readonly dark: string }

const SYSTEM = "system"

const decodeTheme = Schema.decodeUnknownSync(Theme)

const ROLES = Object.keys(Roles.fields)

const cssName = (field: string) => `--${field.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`

export const offeredThemes = (offered: readonly OfferedContribution[]): readonly Theme[] =>
  offered.flatMap((contribution) => {
    try {
      return [decodeTheme(JSON.parse(contribution.table))]
    } catch {
      return []
    }
  })

export const chosenTheme = (themes: readonly Theme[], choice: ThemeChoice, dark: boolean): Theme | undefined => {
  const wanted = choice.theme === SYSTEM ? (dark ? choice.dark : choice.light) : choice.theme
  const appearance = dark ? "dark" : "light"
  return (
    themes.find((theme) => theme.id === wanted) ?? themes.find((theme) => theme.appearance === appearance) ?? themes[0]
  )
}

export const applyTheme = (root: HTMLElement, theme: Theme, higher = false) => {
  const { style } = root
  for (const [field, value] of Object.entries(theme.palette)) style.setProperty(cssName(field), value)
  for (const [name, value] of Object.entries(higher ? strengthened(theme.palette) : {})) style.setProperty(name, value)
  for (const field of ROLES) {
    const value = theme.roles?.[field as keyof typeof Roles.fields]
    if (value == null) style.removeProperty(cssName(field))
    else style.setProperty(cssName(field), value)
  }
  style.setProperty("--term-bg", theme.terminal.background)
  style.colorScheme = theme.appearance
  root.dataset.theme = theme.id
  root.dataset.appearance = theme.appearance
  root.dataset.contrast = higher ? "more" : "normal"
}
