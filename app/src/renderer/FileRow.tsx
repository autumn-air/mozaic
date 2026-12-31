import { Schema } from "effect"
import {
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  useEffect,
  useEffectEvent,
  useRef,
  useState,
} from "react"
import { type Branch, TreeNode } from "../generated/mozaic_ui.ts"
import type { Point } from "./canvas.ts"
import type { Connection } from "./connection.ts"
import type { DraggedEntry } from "./entryDrop.ts"
import { type Naming, stemLength } from "./fileActions.ts"
import { FileIcon, FolderIcon, LinkMark } from "./fileIcons.tsx"
import { type Folding, goneFrom, isOpen, nodeKey, type Relisting, shown, timesChanged } from "./fileTree.ts"
import { tip } from "./kit/tip.ts"
import { NameField } from "./NameField.tsx"
import { type Answering, answered, failure } from "./requests.ts"

const decodeNodes = Schema.decodeUnknownSync(Schema.Array(TreeNode))

export type Rows = {
  readonly connection: Connection
  readonly stream: string
  readonly folding: Folding
  readonly hidden: boolean
  readonly empty: string | null
  readonly selected: string | null
  readonly relisting: Relisting
  readonly revealed: string | null
  readonly focusing: string | null
  readonly onFocused: () => void
  readonly onClick: (node: TreeNode, clicks: number, other: boolean) => void
  readonly onOpen: (node: TreeNode) => void
  readonly onMenu: (node: TreeNode, at: Point) => void
  readonly onGone: (paths: readonly string[]) => void
  readonly onDragged: (entry: DraggedEntry | null) => void
  readonly naming: Naming | null
  readonly onNamed: (name: string) => void
  readonly onNameCancel: () => void
}

const draggedFrom = ({ path, opens, branch, label }: TreeNode): DraggedEntry | null => {
  if (branch !== null && path !== null) return { path, name: label, folder: true }
  return opens === null ? null : { path: opens, name: label, folder: false }
}

const indented = (depth: number) => ({ "--depth": depth }) as CSSProperties

export const menuKeyAt = (event: KeyboardEvent<HTMLElement>): Point | null => {
  if (event.key !== "ContextMenu" && !(event.key === "F10" && event.shiftKey)) return null
  event.preventDefault()
  const box = event.currentTarget.getBoundingClientRect()
  return { x: box.left, y: box.bottom }
}

type NamingRowProps = { depth: number; folder: boolean; name: string; rows: Rows }

function NamingRow({ depth, folder, name, rows }: NamingRowProps) {
  return (
    <div
      role="treeitem"
      aria-level={depth + 2}
      tabIndex={-1}
      className="tree-entry tree-naming"
      style={indented(depth)}
    >
      <span className="tree-mark" aria-hidden="true" />
      {folder ? <FolderIcon open={false} /> : <FileIcon name={name} />}
      <NameField
        initial={name}
        placeholder={name === "" ? (folder ? "New folder name" : "New file name") : "New name"}
        className="name-field tree-name-field"
        selects={stemLength(name, folder)}
        asking
        onDone={rows.onNamed}
        onCancel={rows.onNameCancel}
      />
    </div>
  )
}

type RowProps = { node: TreeNode; depth: number; open: boolean; rows: Rows }

export function FileRow({ node, depth, open, rows }: RowProps) {
  const row = useRef<HTMLButtonElement>(null)
  const folder = node.branch !== null
  const revealed = rows.revealed !== null && rows.revealed === node.path
  const focusing = rows.focusing !== null && rows.focusing === node.path
  const focused = useEffectEvent(() => rows.onFocused())
  useEffect(() => {
    if (revealed) row.current?.scrollIntoView?.({ block: "nearest" })
    if (focusing) {
      row.current?.focus()
      focused()
    }
  }, [revealed, focusing])
  const classes = [
    "tree-entry",
    folder && "branch",
    node.hidden === true && "dotfile",
    rows.selected !== null && rows.selected === node.path && "selected",
  ]
  return (
    <button
      ref={row}
      type="button"
      role="treeitem"
      aria-level={depth + 2}
      aria-expanded={folder ? open : undefined}
      aria-selected={rows.selected === node.path}
      className={classes.filter(Boolean).join(" ")}
      style={indented(depth)}
      {...tip(node.path)}
      onClick={(event) => rows.onClick(node, event.detail, event.metaKey)}
      draggable={draggedFrom(node) !== null}
      onDragStart={(event) => {
        const entry = draggedFrom(node)
        if (entry === null) return event.preventDefault()
        event.dataTransfer.setData("text/plain", entry.path)
        event.dataTransfer.effectAllowed = "copy"
        rows.onDragged(entry)
      }}
      onDragEnd={() => rows.onDragged(null)}
      onDoubleClick={() => rows.onOpen(node)}
      onKeyDown={(event) => {
        const at = node.path === null ? null : menuKeyAt(event)
        if (at !== null) rows.onMenu(node, at)
      }}
      onContextMenu={(event: MouseEvent) => {
        if (node.path === null) return
        event.preventDefault()
        rows.onMenu(node, { x: event.clientX, y: event.clientY })
      }}
    >
      <span className="tree-mark" aria-hidden="true" />
      {folder ? <FolderIcon open={open} /> : <FileIcon name={node.label} />}
      <span className="tree-name">{node.label}</span>
      {node.link === true && <LinkMark />}
    </button>
  )
}

function Entry({ node, depth, rows }: { node: TreeNode; depth: number; rows: Rows }) {
  if (node.path === null && node.action === null && node.branch === null)
    return (
      <p className="hint tree-more" style={indented(depth)}>
        {node.label}
      </p>
    )
  const open = node.branch !== null && node.path !== null && isOpen(rows.folding, node.path, false)
  return (
    <>
      {rows.naming?.kind === "rename" && rows.naming.path === node.path ? (
        <NamingRow depth={depth} folder={rows.naming.folder} name={rows.naming.name} rows={rows} />
      ) : (
        <FileRow node={node} depth={depth} open={open} rows={rows} />
      )}
      {open && node.branch && <Folder branch={node.branch} depth={depth + 1} rows={rows} />}
    </>
  )
}

export function Folder({ branch, depth, rows }: { branch: Branch; depth: number; rows: Rows }) {
  const { connection, stream } = rows
  const { request, payload, lists } = branch
  const [nodes, setNodes] = useState<readonly TreeNode[]>()
  const [problem, setProblem] = useState<string>()
  const asked = useRef(0)
  const listed = useRef<readonly TreeNode[]>(undefined)
  const changed = timesChanged(rows.relisting, lists)
  const heard = useRef(changed)

  const list = useEffectEvent((answering: Answering, request: string, payload: string) => {
    asked.current += 1
    const mine = asked.current
    answered(answering, request, payload).then(
      (reply) => {
        if (mine !== asked.current) return
        const after = decodeNodes(reply)
        const left = listed.current === undefined ? [] : goneFrom(listed.current, after)
        if (left.length > 0) rows.onGone(left)
        listed.current = after
        setProblem(undefined)
        setNodes(after)
      },
      (error: unknown) => {
        if (mine === asked.current) setProblem(failure(error))
      },
    )
  })
  const again = useEffectEvent(() => list({ connection, stream }, request, payload))

  useEffect(() => list({ connection, stream }, request, payload), [connection, stream, request, payload])

  useEffect(() => {
    if (changed === heard.current) return
    heard.current = changed
    again()
  }, [changed])

  if (problem)
    return (
      <p className="hint tree-empty" style={indented(depth)}>
        {problem}
      </p>
    )
  if (!nodes) return null
  const visible = shown(nodes, rows.hidden)
  const { naming } = rows
  const adding = naming !== null && naming.kind !== "rename" && naming.folder === lists ? naming.kind : null
  const added = adding !== null && <NamingRow depth={depth} folder={adding === "folder"} name="" rows={rows} />
  if (visible.length === 0)
    return (
      added ||
      (rows.empty === null ? null : (
        <p className="hint tree-empty" style={indented(depth)}>
          {rows.empty}
        </p>
      ))
    )
  return (
    <>
      {added}
      {visible.map((node) => (
        <Entry key={nodeKey(node)} node={node} depth={depth} rows={rows} />
      ))}
    </>
  )
}
