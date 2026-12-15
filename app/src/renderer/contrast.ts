export type ContrastChoice = "followMacos" | "on" | "off"

export const CONTRAST_QUERY = "(prefers-contrast: more)"

const CHOICES: readonly ContrastChoice[] = ["followMacos", "on", "off"]

export const contrastChoice = (saved: unknown): ContrastChoice =>
  CHOICES.find((choice) => choice === saved) ?? "followMacos"

export const higherContrast = (choice: ContrastChoice, macos: boolean) =>
  choice === "on" || (choice === "followMacos" && macos)

type Strengthened = { readonly fg: string; readonly line: string; readonly muted: string; readonly faint: string }

const towardText = (colour: string, text: string, share: number) =>
  `color-mix(in srgb, ${colour} ${100 - share}%, ${text} ${share}%)`

export const strengthened = ({ fg, line, muted, faint }: Strengthened): Readonly<Record<string, string>> => ({
  "--line": towardText(line, fg, 70),
  "--muted": towardText(muted, fg, 80),
  "--faint": towardText(faint, fg, 80),
})
