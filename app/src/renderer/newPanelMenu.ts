import type { OfferedPanel } from "./atoms.ts"
import { SEND_TO_PANEL } from "./hosts.ts"
import { newPanelLabel } from "./panels.ts"
import { type MenuAction, type MenuRule, type MenuSection, RULE } from "./textMenu.ts"

export const RECENT_KINDS = 3

export const rememberedKinds = (recent: readonly string[], kind: string) =>
  [kind, ...recent.filter((each) => each !== kind)].slice(0, RECENT_KINDS)

export const madeByHand = ({ panel }: OfferedPanel) => panel.bare !== true && panel.unlisted !== true

const SECTIONS = ["New", "Open", "Send"] as const
const SHOWN_SECTIONS = ["New", "Open", "Send", null] as const
const OTHERS = "More"

type Sectioned = { readonly section: (typeof SECTIONS)[number] | null; readonly label: string }

const capitalized = (text: string) => `${text.charAt(0).toUpperCase()}${text.slice(1)}`

export const sectionedLabel = (label: string): Sectioned => {
  const section = SECTIONS.find((each) => label.startsWith(`${each} `))
  return section ? { section, label: capitalized(label.slice(section.length + 1)) } : { section: null, label }
}

export const newPanelEntries = (
  offered: ReadonlyMap<string, OfferedPanel>,
  recent: readonly string[],
  choose: (offered: OfferedPanel) => void,
  onTypes: () => void,
  keysOf: (kind: string) => string | null = () => null,
): readonly (MenuAction | MenuRule | MenuSection)[] => {
  const action = (each: OfferedPanel, label = newPanelLabel(each.panel)): MenuAction => ({
    label,
    icon: each.panel.icon,
    shortcut: keysOf(each.kind),
    run: () => choose(each),
  })
  const listed = (each: OfferedPanel) => madeByHand(each) && each.kind !== SEND_TO_PANEL
  const recents = recent
    .flatMap((kind) => offered.get(kind) ?? [])
    .filter(listed)
    .map((each) => action(each))
  const all = [...offered.values()]
    .filter(listed)
    .map((each) => ({ each, ...sectionedLabel(newPanelLabel(each.panel)) }))
    .sort((a, b) => a.label.localeCompare(b.label))
  const inSection = (section: Sectioned["section"]): readonly (MenuAction | MenuSection)[] => {
    const held = all.filter((entry) => entry.section === section)
    const heading = [{ section: section ?? OTHERS }]
    return held.length === 0 ? [] : [...heading, ...held.map(({ each, label }) => action(each, label))]
  }
  const sections = SHOWN_SECTIONS.flatMap(inSection)
  return [
    ...(recents.length > 0 ? [...recents, RULE] : []),
    ...sections,
    ...(sections.length > 0 ? [RULE] : []),
    { label: "Panel types…", run: onTypes },
  ]
}
