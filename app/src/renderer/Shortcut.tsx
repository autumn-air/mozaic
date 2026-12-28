import { keycaps, spokenKeys } from "./shortcutKeys.ts"

export function ShortcutView({ keys }: { keys: string }) {
  const caps = keycaps(keys)
  if (caps.length === 0) return null
  return (
    <span className="kit-shortcut" role="img" aria-label={spokenKeys(caps)}>
      {caps.map((cap) => (
        <kbd key={cap}>{cap}</kbd>
      ))}
    </span>
  )
}
