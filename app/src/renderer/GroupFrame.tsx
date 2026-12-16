import { type CSSProperties, type PointerEvent, useEffect, useEffectEvent, useRef } from "react"
import type { Group } from "../generated/mozaic_workspace.ts"
import { RightClickBox } from "./ChoiceMenu.tsx"
import type { Rect } from "./canvas.ts"
import { MenuItem } from "./kit/Menu.tsx"
import { tip } from "./kit/tip.ts"
import { NameField } from "./NameField.tsx"

type Props = {
  group: Group
  color: string
  frame: Rect
  count: number
  collapsed: boolean
  renaming: boolean
  onToggle: () => void
  onDrag: (event: PointerEvent<HTMLElement>) => void
  onRename: () => void
  onRenamed: (name: string | null) => void
}

export function GroupFrame({
  group,
  color,
  frame,
  count,
  collapsed,
  renaming,
  onToggle,
  onDrag,
  onRename,
  onRenamed,
}: Props) {
  const head = useRef<HTMLElement>(null)
  const rename = useEffectEvent(onRename)
  const style = {
    left: frame.x,
    top: frame.y,
    width: frame.w,
    height: frame.h,
    "--gc": `var(--${color})`,
  } as CSSProperties

  useEffect(() => {
    const held = head.current
    if (!held) return
    const onName = (event: MouseEvent) => {
      if (event.target instanceof Element && event.target.closest(".gframe-name")) rename()
    }
    held.addEventListener("dblclick", onName)
    return () => held.removeEventListener("dblclick", onName)
  }, [])

  return (
    <section className={collapsed ? "gframe collapsed" : "gframe"} data-group={group.group} style={style}>
      <header ref={head} onPointerDown={onDrag}>
        <button
          type="button"
          className="gframe-fold"
          aria-label={collapsed ? `Expand ${group.name}` : `Collapse ${group.name}`}
          aria-expanded={!collapsed}
          onClick={onToggle}
        >
          {collapsed ? "▸" : "▾"}
        </button>
        {renaming ? (
          <GroupName name={group.name} onDone={onRenamed} />
        ) : (
          <b className="gframe-name" {...tip("Double-click to rename")}>
            {group.name}
          </b>
        )}
        <span className="gframe-count">
          {count} {count === 1 ? "panel" : "panels"}
        </span>
      </header>
    </section>
  )
}

export function GroupName({ name, onDone }: { name: string; onDone: (name: string | null) => void }) {
  return (
    <NameField
      initial={name}
      placeholder="Group name"
      className="g-rename"
      onDone={onDone}
      onCancel={() => onDone(null)}
    />
  )
}

type MenuProps = {
  at: { x: number; y: number }
  group: Group
  color: string
  swatches: readonly string[]
  collapsed: boolean
  avoiding: string
  onRename: () => void
  onToggle: () => void
  onColor: (color: string) => void
  onUnlink: () => void
  onMove?: (() => void) | undefined
  onClose: () => void
}

export function GroupMenu({
  at,
  color: current,
  swatches,
  collapsed,
  avoiding,
  onRename,
  onToggle,
  onColor,
  onUnlink,
  onMove,
  onClose,
}: MenuProps) {
  return (
    <RightClickBox label="Group actions" placed={{ at }} onClose={onClose}>
      <MenuItem label="Rename" onClick={onRename} />
      <MenuItem label={collapsed ? "Expand" : "Collapse"} onClick={onToggle} />
      <fieldset className="group-colors" aria-label="Color">
        {swatches
          .filter((color) => color !== avoiding)
          .map((color) => (
            <button
              key={color}
              type="button"
              role="menuitemradio"
              aria-checked={color === current}
              aria-label={color}
              {...tip(color)}
              className="group-color"
              style={{ "--gc": `var(--${color})` } as CSSProperties}
              onClick={() => onColor(color)}
            />
          ))}
      </fieldset>
      <MenuItem label="Unlink panels" onClick={onUnlink} />
      {onMove && <MenuItem label="Move to New Workspace" onClick={onMove} />}
    </RightClickBox>
  )
}

type UnlinkProps = { at: { x: number; y: number }; group: Group; onUnlink: () => void; onClose: () => void }

export function UnlinkMenu({ at, group, onUnlink, onClose }: UnlinkProps) {
  return (
    <RightClickBox label="Panel actions" placed={{ at }} onClose={onClose}>
      <MenuItem label={`Unlink from ${group.name}`} onClick={onUnlink} />
    </RightClickBox>
  )
}
