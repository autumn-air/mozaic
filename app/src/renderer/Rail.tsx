import { useAtomValue } from "@effect/atom-react"
import { Effect } from "effect"
import { type ComponentProps, type ReactNode, useState } from "react"
import {
  awayFrom,
  chosenOpening,
  droppedApp,
  hiddenApp,
  movedApp,
  OPENINGS,
  type Opens,
  openingOf,
  type Rails,
  railsOf,
  SIDES,
  type Side,
  takenOver,
} from "./apps.ts"
import { dockHoverAtom, railAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { CANVAS } from "./kinds.ts"

type RailProps = { side: Side; label: string; children?: ReactNode } & Omit<ComponentProps<"nav">, "className">

export function Rail({ side, label, children, ...rest }: RailProps) {
  const hovered = useAtomValue(dockHoverAtom) === side
  return (
    <nav className={`rail ${side}`} aria-label={label} data-docking={hovered ? "" : undefined} {...rest}>
      {children}
    </nav>
  )
}

type ToggleProps = { label: string; pressed?: boolean; onToggle: () => void; children: ReactNode } & Omit<
  ComponentProps<"button">,
  "className" | "onClick"
>

export function RailToggle({ label, pressed, onToggle, children, ...rest }: ToggleProps) {
  return (
    <button
      type="button"
      className="rail-toggle"
      aria-label={label}
      title={label}
      aria-pressed={pressed}
      onMouseDown={(event) => event.preventDefault()}
      onClick={onToggle}
      {...rest}
    >
      {children}
    </button>
  )
}

export type ArrangedRail = ReturnType<typeof useArrangedRail>

export const useArrangedRail = (connection: Connection, apps: readonly string[], homes: ReadonlyMap<string, Side>) => {
  const { hidden, placed, chosen } = useAtomValue(railAtom)
  const [problem, setProblem] = useState<string>()
  const failed = (error: unknown) => setProblem(error instanceof Error ? error.message : String(error))
  const save = (setting: string, value: readonly string[]) =>
    Effect.runPromise(connection.saveSetting(CANVAS, [setting], value)).catch(failed)
  const place = (next: Rails) => {
    setProblem(undefined)
    for (const side of SIDES) {
      if (next[side].join() !== placed[side].join()) save(`${side}Rail`, next[side])
    }
  }
  const rails = railsOf(apps, placed, homes)
  const shown = (side: Side) => rails[side].filter((app) => !hidden.includes(app))
  return {
    rails,
    shown,
    hidden,
    chosen,
    away: awayFrom(apps, placed),
    problem,
    fail: setProblem,
    move: (app: string, by: 1 | -1) => place(movedApp(apps, placed, hidden, app, by, homes)),
    drop: (app: string, side: Side, before: string | null) => place(droppedApp(apps, placed, app, side, before, homes)),
    takeOver: (old: string | null, app: string, side: Side) => place(takenOver(apps, placed, old, app, side, homes)),
    hide: (app: string, hide: boolean) => {
      setProblem(undefined)
      save("hiddenApps", hiddenApp(hidden, app, hide))
    },
    opening: (app: string, standard: Opens) => openingOf(app, standard, chosen),
    openIn: (app: string, where: Opens) => {
      setProblem(undefined)
      const next = chosenOpening(chosen, app, where)
      for (const each of OPENINGS) {
        if (next[each].join() !== chosen[each].join()) save(`${each}Apps`, next[each])
      }
    },
  }
}
