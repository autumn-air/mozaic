import {
  type ButtonHTMLAttributes,
  createContext,
  type KeyboardEvent,
  type ReactNode,
  type Ref,
  type RefObject,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react"
import { useAway } from "../away.ts"
import { EmptyView } from "../EmptyView.tsx"
import { emptyOf } from "../empty.ts"
import { type Placement, usePlaced } from "../fitted.ts"
import { ChevronRightIcon, NamedIcon } from "../icons.tsx"
import { useMenuKeys } from "../menuKeys.ts"
import { Overlay } from "../Overlay.tsx"
import type { Heading } from "../textMenu.ts"
import { FILTER_PAST, MENU_ITEMS, matches } from "./menuFilter.ts"
import { tip } from "./tip.ts"

export const MENUS = ".kit-menu"

const Filter = createContext("")

export const useMenuFilter = () => useContext(Filter)

const filtering = (filter: string) => filter.trim() !== ""

type Props = {
  label: string
  placed: Placement
  keeps?: string
  id?: string
  focused?: boolean
  wide?: boolean
  filtered?: boolean
  className?: string
  onBack?: () => void
  onClose: () => void
  children: ReactNode
}

const kept = (keeps: string | undefined) => (keeps === undefined ? MENUS : `${MENUS}, ${keeps}`)

export function Menu(props: Props) {
  return "inline" in props.placed ? <InlineMenu {...props} /> : <FloatingMenu {...props} />
}

function FloatingMenu({ keeps, onClose, ...rest }: Props) {
  return (
    <Overlay layer="menu" onDismiss={onClose} keeps={keeps}>
      <MenuFrame {...rest} onClose={onClose} />
    </Overlay>
  )
}

function InlineMenu({ keeps, onClose, ...rest }: Props) {
  const box = useRef<HTMLDivElement>(null)
  useAway(box, onClose, kept(keeps))
  return <MenuFrame {...rest} box={box} onClose={onClose} />
}

type FrameProps = Omit<Props, "keeps"> & { box?: RefObject<HTMLDivElement | null> }

const counted = (held: HTMLElement | null) => held?.querySelectorAll(MENU_ITEMS).length ?? 0

const printable = (event: KeyboardEvent) => event.key.length === 1 && !event.metaKey && !event.ctrlKey && !event.altKey

function MenuFrame({
  label,
  placed,
  id,
  focused = true,
  wide = false,
  filtered = false,
  className,
  onBack,
  onClose,
  children,
  box,
}: FrameProps) {
  const own = useRef<HTMLDivElement>(null)
  const held = box ?? own
  const field = useRef<HTMLInputElement>(null)
  const [filterable, setFilterable] = useState(false)
  const [filter, setFilter] = useState("")
  const [unmatched, setUnmatched] = useState(false)
  useMenuKeys(held, onClose, { focused, onBack })
  const style = usePlaced(held, placed)

  useLayoutEffect(() => {
    const count = counted(held.current)
    if (filtered || count > FILTER_PAST) setFilterable(true)
    setUnmatched(filtering(filter) && count === 0)
  })

  useEffect(() => {
    if (filterable && focused) field.current?.focus({ preventScroll: true })
  }, [filterable, focused])

  const typedAhead = (event: KeyboardEvent<HTMLDivElement>) => {
    const input = field.current
    if (input && event.target !== input && printable(event)) input.focus({ preventScroll: true })
  }

  const chooseFirst = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key !== "Enter") return
    event.preventDefault()
    held.current?.querySelector<HTMLElement>(MENU_ITEMS)?.click()
  }

  const classes = ["kit-menu", wide ? "wide" : null, className].filter(Boolean).join(" ")
  return (
    <div ref={held} id={id} className={classes} role="menu" aria-label={label} style={style} onKeyDown={typedAhead}>
      {filterable && (
        <input
          ref={field}
          className="kit-menu-filter"
          type="search"
          aria-label={`Filter ${label}`}
          placeholder="Filter"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
          onKeyDown={chooseFirst}
        />
      )}
      <Filter value={filter}>{children}</Filter>
      {unmatched && <EmptyView className="kit-menu-empty" empty={emptyOf("No matches")} />}
    </div>
  )
}

type ItemProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, "type" | "role" | "value"> & {
  label: string
  detail?: string | null
  icon?: string | null
  lead?: ReactNode
  value?: string | null
  shortcut?: string | null
  checked?: boolean
  checkbox?: boolean
  submenu?: boolean
  active?: boolean
  ref?: Ref<HTMLButtonElement>
}

const roleOf = (checked: boolean | undefined, checkbox: boolean) =>
  checked === undefined
    ? ({ role: "menuitem" } as const)
    : ({ role: checkbox ? "menuitemcheckbox" : "menuitemradio", "aria-checked": checked } as const)

export function MenuItem({
  label,
  detail,
  icon,
  lead,
  value,
  shortcut,
  checked,
  checkbox = false,
  submenu = false,
  active = false,
  className,
  title,
  ref,
  ...rest
}: ItemProps) {
  const filter = useMenuFilter()
  if (!matches(filter, label, detail)) return null
  const classes = ["kit-menu-item", active ? "active" : null, className].filter(Boolean).join(" ")
  return (
    <button
      ref={ref}
      type="button"
      {...roleOf(checked, checkbox)}
      aria-haspopup={submenu ? "menu" : undefined}
      className={classes}
      {...tip(title)}
      {...rest}
    >
      <span className="kit-menu-icon" aria-hidden="true">
        {checked ? "✓" : icon != null && <NamedIcon name={icon} title={label} />}
      </span>
      <span className="kit-menu-text">
        <span className="kit-menu-name">
          {lead}
          {label}
        </span>
        {detail != null && detail !== "" && <small className="kit-menu-detail">{detail}</small>}
      </span>
      {value != null && <span className="kit-menu-value">{value}</span>}
      {shortcut != null && <kbd className="kit-menu-shortcut">{shortcut}</kbd>}
      {submenu && (
        <span className="kit-menu-chevron" aria-hidden="true">
          <ChevronRightIcon />
        </span>
      )}
    </button>
  )
}

export function MenuGroup({ label }: { label: string }) {
  const filter = useMenuFilter()
  if (filtering(filter)) return null
  return (
    <div className="kit-menu-group" role="presentation">
      {label}
    </div>
  )
}

export function MenuSeparator() {
  const filter = useMenuFilter()
  return filtering(filter) ? null : <hr className="kit-menu-separator" />
}

export function MenuHeading({ heading }: { heading: Heading }) {
  return (
    <div className="kit-menu-heading" aria-hidden="true">
      <b className="kit-menu-heading-name">{heading.name}</b>
      {heading.detail !== null && <span>{heading.detail}</span>}
    </div>
  )
}
