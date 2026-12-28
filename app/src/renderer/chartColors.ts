import type { Series, Tone } from "../generated/mozaic_ui.ts"

const TONES: Readonly<Record<Tone, string>> = {
  ok: "var(--ok)",
  warn: "var(--warn)",
  bad: "var(--bad)",
  info: "var(--accent)",
  idle: "var(--faint)",
}

const TURNS = ["var(--accent)", "var(--yellow)", "var(--teal)", "var(--pink)", "var(--purple)", "var(--green)"]

export const toneColor = (tone: Tone | null, turn = 0) =>
  tone === null ? (TURNS[turn % TURNS.length] ?? "var(--accent)") : TONES[tone]

export const seriesColor = ({ tone }: Series, turn: number) => toneColor(tone, turn)
