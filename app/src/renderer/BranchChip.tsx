import { useAtomValue } from "@effect/atom-react"
import { Schema } from "effect"
import { useEffect, useState } from "react"
import { Repo } from "../generated/mozaic_git.ts"
import { fileCheckoutAtom, keysAtom, linkedTerminalAtom, terminalRepoAtom } from "./atoms.ts"
import { branched } from "./branchChip.ts"
import type { Connection } from "./connection.ts"
import { GIT_REPO_OF } from "./hosts.ts"
import { FILE } from "./kinds.ts"
import { Badge } from "./kit/Badge.tsx"
import { tip } from "./kit/tip.ts"
import { answered } from "./requests.ts"

const decodeRepo = Schema.decodeUnknownSync(Schema.NullOr(Repo))

type Props = { connection: Connection; panel: string; kind: string }

type Asked = { connection: Connection; path: string; terminal: string; there: Repo | null }

function Branch({ connection, path, terminal, there }: Asked) {
  const [repo, setRepo] = useState<Repo | null>(null)

  useEffect(() => {
    let current = true
    answered({ connection, stream: terminal }, GIT_REPO_OF, JSON.stringify({ path })).then(
      (found) => current && setRepo(decodeRepo(found)),
      () => current && setRepo(null),
    )
    return () => {
      current = false
    }
  }, [connection, path, terminal])

  const shown = branched(repo, there)
  return shown === null ? null : (
    <Badge
      text={shown.branch}
      tone="info"
      icon="⎇"
      className="branch-chip"
      role="img"
      aria-label={shown.title}
      {...tip(shown.title)}
    />
  )
}

function FileBranch({ connection, panel }: Omit<Props, "kind">) {
  const path = useAtomValue(keysAtom).get(panel) ?? null
  const terminal = useAtomValue(linkedTerminalAtom(panel))
  const there = useAtomValue(terminalRepoAtom(terminal ?? ""))
  const checkout = useAtomValue(fileCheckoutAtom(panel))
  if (path === null || terminal === null) return null
  const standing = [there, checkout].map((repo) => (repo === null ? "" : `${repo.root}\n${repo.branch}`)).join("\n")
  return <Branch key={standing} connection={connection} path={path} terminal={terminal} there={there} />
}

export function BranchChip({ connection, panel, kind }: Props) {
  return kind === FILE ? <FileBranch connection={connection} panel={panel} /> : null
}
