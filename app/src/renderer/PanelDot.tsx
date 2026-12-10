import { useAtomValue } from "@effect/atom-react"
import { useState } from "react"
import type { Progress } from "../generated/mozaic_ui.ts"
import { panelStandingAtom, settingValuesAtom } from "./atoms.ts"
import { tip } from "./kit/tip.ts"
import { quietAfterOf } from "./ProgressView.tsx"
import { lineOf } from "./progress.ts"
import { RunMark } from "./RunMark.tsx"

type Props = { kind: string; panel: string }

function Dot({ pkg, progress }: { pkg: string; progress: Progress }) {
  const [now, setNow] = useState(() => Date.now())
  const quietAfter = quietAfterOf(useAtomValue(settingValuesAtom(pkg)), progress)
  const text = lineOf(progress, now, quietAfter).text
  return (
    <span className="panel-dot" role="img" aria-label={text} {...tip(text)} onPointerEnter={() => setNow(Date.now())}>
      <RunMark state={progress.state} />
    </span>
  )
}

export function PanelDot({ kind, panel }: Props) {
  const standing = useAtomValue(panelStandingAtom(kind, panel))
  return standing === null ? null : <Dot pkg={standing.pkg} progress={standing.progress} />
}
