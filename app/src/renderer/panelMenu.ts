import type { Entry, Sent } from "../generated/mozaic_ui.ts"
import type { MenuAction, MenuChoice } from "./textMenu.ts"

export const panelMenuChoices = (entries: readonly Entry[], send: (sent: Sent) => void): readonly MenuChoice[] =>
  entries.flatMap((entry): readonly MenuChoice[] => {
    const { label, description, current, does } = entry
    if (does._tag === "request")
      return [{ label, description, current, run: () => send({ request: does.request, payload: does.payload }) }]
    if (does._tag === "submenu")
      return [
        {
          label,
          choices: does.value.map(
            (pick): MenuAction => ({
              label: pick.label,
              description: pick.description,
              current: pick.current,
              swatch: pick.swatch,
              run: () => send(pick.sent),
            }),
          ),
        },
      ]
    return []
  })
