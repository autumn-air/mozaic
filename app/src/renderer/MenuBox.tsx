import { type ReactNode, useRef } from "react"
import { useAway } from "./away.ts"
import { type Placement, usePlaced } from "./fitted.ts"
import { useMenuKeys } from "./menuKeys.ts"
import { Overlay } from "./Overlay.tsx"

type Props = {
  label: string
  className: string
  placed: Placement
  keeps?: string
  id?: string
  focused?: boolean
  onBack?: () => void
  onClose: () => void
  children: ReactNode
}

const FLOATING = ".floating-menu"

const kept = (keeps: string | undefined) => (keeps === undefined ? FLOATING : `${FLOATING}, ${keeps}`)

export function MenuBox(props: Props) {
  return "inline" in props.placed ? <InlineMenu {...props} /> : <FloatingMenu {...props} />
}

function FloatingMenu({ keeps, onClose, ...rest }: Props) {
  return (
    <Overlay layer="menu" onDismiss={onClose} keeps={kept(keeps)}>
      <Menu {...rest} onClose={onClose} />
    </Overlay>
  )
}

function InlineMenu({ keeps, onClose, ...rest }: Props) {
  const box = useRef<HTMLDivElement>(null)
  useAway(box, onClose, kept(keeps))
  return <Menu {...rest} box={box} onClose={onClose} />
}

type MenuProps = Omit<Props, "keeps"> & { box?: React.RefObject<HTMLDivElement | null> }

function Menu({ label, className, placed, id, focused, onBack, onClose, children, box }: MenuProps) {
  const own = useRef<HTMLDivElement>(null)
  const held = box ?? own
  useMenuKeys(held, onClose, { focused, onBack })
  const style = usePlaced(held, placed)
  return (
    <div ref={held} id={id} className={className} role="menu" aria-label={label} style={style}>
      {children}
    </div>
  )
}
