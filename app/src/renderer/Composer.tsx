import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { type ComposerState, composerAtom, inputModesAtom } from "./atoms.ts"
import { CommandInput } from "./CommandInput.tsx"
import { ComposerField } from "./ComposerField.tsx"
import type { Connection } from "./connection.ts"
import { Live } from "./Live.tsx"
import { StatusRows } from "./ModeBars.tsx"
import { PromptLine } from "./PromptLine.tsx"
import type { Metrics } from "./painter.ts"
import { SearchInput } from "./SearchInput.tsx"

type Props = { connection: Connection; stream: string; metrics: Metrics; onSent: () => void }

const SHELL: ComposerState = { mode: "shell" }

export function Composer({ connection, stream, metrics, onSent }: Props) {
  const kept = useAtomValue(composerAtom(stream))
  const modes = useAtomValue(inputModesAtom)
  const field = kept.mode === "field" ? modes.find(({ value }) => value.prefix === kept.prefix) : undefined
  const composer = kept.mode !== "field" || field ? kept : SHELL
  const setComposer = useAtomSet(composerAtom(stream))
  const toShell = () => setComposer(SHELL)
  return (
    <div className="composer" data-mode={composer.mode}>
      <StatusRows connection={connection} stream={stream} />
      <PromptLine connection={connection} stream={stream} />
      {composer.mode === "command" ? (
        <CommandInput connection={connection} stream={stream} ran={composer.ran} onShell={toShell} />
      ) : composer.mode === "search" ? (
        <SearchInput stream={stream} onShell={toShell} />
      ) : field ? (
        <ComposerField
          connection={connection}
          stream={stream}
          pkg={field.pkg}
          mode={field.value}
          onSent={onSent}
          onShell={toShell}
        />
      ) : (
        <Live
          connection={connection}
          stream={stream}
          metrics={metrics}
          onSent={onSent}
          onField={(prefix) => setComposer({ mode: "field", prefix })}
          onSearch={() => setComposer({ mode: "search" })}
        />
      )}
    </div>
  )
}
