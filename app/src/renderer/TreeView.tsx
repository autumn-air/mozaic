import { Schema } from "effect"
import { type MouseEvent, useEffect, useRef, useState } from "react"
import { type Action, type Branch, type Tree, TreeNode } from "../generated/mozaic_ui.ts"
import { type Choice, ChoiceMenu } from "./ChoiceMenu.tsx"
import type { Point } from "./canvas.ts"
import type { Connection } from "./connection.ts"
import { Problem } from "./Problem.tsx"
import { answered } from "./requests.ts"
import { useSelectionMenu } from "./Selections.tsx"
import { wholeFile } from "./selections.ts"
import { useTreeKeys } from "./treeKeys.ts"

const INDENT = 12

const decodeNodes = Schema.decodeUnknownSync(Schema.Array(TreeNode))

const failure = (error: unknown) => (error instanceof Error ? error.message : String(error))

type Shared = {
  connection: Connection
  stream: string
  empty: string | null
  onAct: (action: Action) => void
  onMenu: (node: TreeNode, at: Point) => void
}

const menuOf = (onMenu: Shared["onMenu"], node: TreeNode) => (event: MouseEvent) => {
  if (node.path === null) return
  event.preventDefault()
  onMenu(node, { x: event.clientX, y: event.clientY })
}

function Opened({
  connection,
  stream,
  empty,
  onAct,
  onMenu,
  branch,
  depth,
}: Shared & { branch: Branch; depth: number }) {
  const { request, payload } = branch
  const [nodes, setNodes] = useState<readonly TreeNode[]>()
  const [problem, setProblem] = useState<string>()

  useEffect(() => {
    setProblem(undefined)
    answered({ connection, stream }, request, payload).then(
      (reply) => setNodes(decodeNodes(reply)),
      (error: unknown) => setProblem(failure(error)),
    )
  }, [connection, stream, request, payload])

  if (problem) return <Problem text={problem} />
  if (!nodes) return null
  if (nodes.length === 0) {
    return empty === null ? null : (
      <p className="hint tree-empty" style={{ paddingLeft: (depth + 1) * INDENT }}>
        {empty}
      </p>
    )
  }
  return nodes.map((node) => (
    <Node
      key={node.label}
      connection={connection}
      stream={stream}
      empty={empty}
      onAct={onAct}
      onMenu={onMenu}
      node={node}
      depth={depth}
    />
  ))
}

function Node({ node, depth, ...shared }: Shared & { node: TreeNode; depth: number }) {
  const [open, setOpen] = useState(false)
  const indent = { paddingLeft: depth * INDENT + 6 }
  const { branch, action } = node
  if (!branch) {
    return (
      <button
        type="button"
        role="treeitem"
        aria-level={depth + 1}
        className="tree-entry"
        style={indent}
        onClick={() => action && shared.onAct(action)}
        onContextMenu={menuOf(shared.onMenu, node)}
      >
        <span className="tree-mark" aria-hidden="true" />
        <span className="tree-name">{node.label}</span>
      </button>
    )
  }
  return (
    <>
      <button
        type="button"
        role="treeitem"
        aria-level={depth + 1}
        aria-expanded={open}
        className="tree-entry branch"
        style={indent}
        onClick={() => setOpen(!open)}
        onContextMenu={menuOf(shared.onMenu, node)}
      >
        <span className="tree-mark" aria-hidden="true">
          {open ? "▾" : "▸"}
        </span>
        <span className="tree-name">{node.label}</span>
      </button>
      {open && <Opened {...shared} branch={branch} depth={depth + 1} />}
    </>
  )
}

type Props = { connection: Connection; stream: string; pkg: string; tree: Tree; onAct: (action: Action) => void }

type Menu = { readonly at: Point; readonly label: string; readonly choices: readonly Choice[] }

export function TreeView({ connection, stream, pkg, tree, onAct }: Props) {
  const holder = useRef<HTMLDivElement>(null)
  const [menu, setMenu] = useState<Menu>()
  const actionsFor = useSelectionMenu(connection)
  useTreeKeys(holder)

  const onMenu = (node: TreeNode, at: Point) => {
    const { action, path } = node
    const opens: readonly Choice[] = action ? [{ label: action.label, run: () => onAct(action) }] : []
    const offered = tree.panel === null || path === null ? [] : actionsFor(wholeFile(tree.panel, path, pkg), at)
    const choices = [...opens, ...offered]
    if (choices.length > 0) setMenu({ at, label: node.label, choices })
  }

  return (
    <div ref={holder} className="tree" role="tree" aria-label={tree.label}>
      <Opened
        connection={connection}
        stream={stream}
        empty={tree.empty}
        onAct={onAct}
        onMenu={onMenu}
        branch={tree.top}
        depth={0}
      />
      {menu && <ChoiceMenu {...menu} onClose={() => setMenu(undefined)} />}
    </div>
  )
}
