import type { WantedPanel } from "./panels.ts"

const SHOW_ME_FOLDER = "/show-me/"

export const isShowMe = (wanted: Pick<WantedPanel, "key">) => wanted.key?.includes(SHOW_ME_FOLDER) === true

export const besideFocused = (wanted: WantedPanel, panels: readonly string[], focused: string | null): WantedPanel =>
  isShowMe(wanted)
    ? {
        ...wanted,
        beside: focused !== null && panels.includes(focused) ? focused : wanted.beside,
        claude: false,
        nearby: true,
      }
    : wanted
