import type { OfferedPanel } from "./atoms.ts"
import { newPanelLabel } from "./panels.ts"
import { type MenuAction, type MenuRule, RULE } from "./textMenu.ts"

export const RECENT_KINDS = 3

export const rememberedKinds = (recent: readonly string[], kind: string) =>
  [kind, ...recent.filter((each) => each !== kind)].slice(0, RECENT_KINDS)

const byLabel = (a: MenuAction, b: MenuAction) => a.label.localeCompare(b.label)

export const madeByHand = ({ panel }: OfferedPanel) => panel.bare !== true

export const newPanelEntries = (
  offered: ReadonlyMap<string, OfferedPanel>,
  recent: readonly string[],
  choose: (offered: OfferedPanel) => void,
  onTypes: () => void,
): readonly (MenuAction | MenuRule)[] => {
  const action = (each: OfferedPanel): MenuAction => ({
    label: newPanelLabel(each.panel),
    icon: each.panel.icon,
    run: () => choose(each),
  })
  const recents = recent
    .flatMap((kind) => offered.get(kind) ?? [])
    .filter(madeByHand)
    .map(action)
  const all = [...offered.values()].filter(madeByHand).map(action).sort(byLabel)
  return [
    ...(recents.length > 0 ? [...recents, RULE] : []),
    ...all,
    ...(all.length > 0 ? [RULE] : []),
    { label: "Panel types…", run: onTypes },
  ]
}
