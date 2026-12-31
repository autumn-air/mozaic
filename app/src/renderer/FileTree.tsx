import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { Schema } from "effect"
import { type KeyboardEvent, type MouseEvent, useContext, useEffect, useEffectEvent, useRef, useState } from "react"
import { Repo } from "../generated/mozaic_git.ts"
import type { Action, FileTree, TreeNode, TreeRoot } from "../generated/mozaic_ui.ts"
import {
  draggedEntryAtom,
  focusedPanelAtom,
  foldingAtom,
  keysAtom,
  placedItemsAtom,
  revealWantedAtom,
  settingOnAtom,
} from "./atoms.ts"
import { chooseFile } from "./bridge.ts"
import { type Choice, ChoiceMenu } from "./ChoiceMenu.tsx"
import type { Point } from "./canvas.ts"
import type { Connection } from "./connection.ts"
import { EmptyView } from "./EmptyView.tsx"
import { Folder, menuKeyAt, type Rows } from "./FileRow.tsx"
import { fileChoices, movedPaths, type Naming, panelsInside, parentOf } from "./fileActions.ts"
import { Glyph } from "./fileIcons.tsx"
import {
  changedIn,
  closedGone,
  collapsed,
  everyFolderAgain,
  folderToAdd,
  foldingFor,
  inside,
  isOpen,
  isRoot,
  NOTHING_RELISTED,
  revealedIn,
  selectionKept,
  toggled,
  within,
} from "./fileTree.ts"
import {
  FILE_FOLLOW_RENAME,
  FILE_NEW_FILE,
  FILE_NEW_FOLDER,
  FILE_RENAME,
  FILE_REVEAL,
  FILE_TRASH,
  GIT_REPO_OF,
} from "./hosts.ts"
import { ItemSegment } from "./ItemSegment.tsx"
import { useKeptScroll } from "./keptScroll.ts"
import { badgesOf } from "./kit/Badge.tsx"
import { Button } from "./kit/Button.tsx"
import { tip } from "./kit/tip.ts"
import { NoFolders } from "./NoFolders.tsx"
import { Problem } from "./Problem.tsx"
import { OpenBeside, type Opening } from "./panel.ts"
import { addFolder, removeFolder } from "./panels.ts"
import { useTextScale } from "./panelsKept.ts"
import { itemsIn } from "./places.ts"
import { RevealOffer } from "./RevealOffer.tsx"
import { answered, failure, requested, settingsSaved } from "./requests.ts"
import { useSelectionMenu } from "./Selections.tsx"
import { wholeFile } from "./selections.ts"
import { scaledStyle } from "./textSize.ts"
import { useTreeKeys } from "./treeKeys.ts"

const COLLAPSE = "M5.5 2.5h8v8M2.5 5.5h8v8h-8zM4.5 9.5h4"
const EYE = "M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8zM8 6a2 2 0 1 0 0 4 2 2 0 0 0 0-4z"
const MORE = "M3.5 8h.01M8 8h.01M12.5 8h.01"
const ADD = "M8 2.5a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11zM8 5.5v5M5.5 8h5"
const ROOT = "M2 4.5h4l1.5 1.5H14v6.5H2z"

type Menu = { readonly at: Point; readonly label: string; readonly choices: readonly Choice[] }

const decodeRepo = Schema.decodeUnknownSync(Schema.NullOr(Repo))

type Offer = { readonly path: string; readonly folder: string }

const decodeChanged = Schema.decodeUnknownSync(
  Schema.fromJsonString(Schema.Struct({ folders: Schema.Array(Schema.String) })),
)

type TreeRows = Omit<Rows, "onMenu"> & { readonly onMenu: (node: TreeNode, at: Point, root: string) => void }

type RootProps = {
  connection: Connection
  root: TreeRoot
  rows: TreeRows
  onToggle: () => void
  onMenu: (at: Point) => void
  onProblem: (problem: string) => void
}

type NoRootsProps = { title: string | null; icon: string | null; detail: string }

function NoRoots({ title, icon, detail }: NoRootsProps) {
  if (title === null) return <p className="hint explorer-empty">{detail}</p>
  return <EmptyView empty={{ icon, title, detail, action: null }} />
}

function RootView({ connection, root, rows, onToggle, onMenu, onProblem }: RootProps) {
  const placed = itemsIn(useAtomValue(placedItemsAtom), root.place)
  const open = isOpen(rows.folding, root.path, true)
  const menuAt = (event: MouseEvent) => {
    event.preventDefault()
    event.stopPropagation()
    onMenu({ x: event.clientX, y: event.clientY })
  }
  return (
    <>
      <div
        role="treeitem"
        aria-level={1}
        aria-expanded={open}
        tabIndex={-1}
        className="explorer-root"
        aria-label={root.label}
        {...tip(root.path)}
        onClick={(event) => {
          if (!(event.target instanceof Element && event.target.closest("button") !== null)) onToggle()
        }}
        onKeyDown={(event: KeyboardEvent<HTMLDivElement>) => {
          if (event.target !== event.currentTarget) return
          const at = menuKeyAt(event)
          if (at !== null) return onMenu(at)
          if (event.key !== "Enter" && event.key !== " ") return
          event.preventDefault()
          onToggle()
        }}
        onContextMenu={menuAt}
        draggable
        onDragStart={(event) => {
          event.dataTransfer.setData("text/plain", root.path)
          event.dataTransfer.effectAllowed = "copy"
          rows.onDragged({ path: root.path, name: root.label, folder: true })
        }}
        onDragEnd={() => rows.onDragged(null)}
      >
        <span className="tree-mark" aria-hidden="true" />
        <span className="root-icon" aria-hidden="true">
          <Glyph d={ROOT} />
        </span>
        <span className="root-name">{root.label}</span>
        {root.detail !== null && <span className="root-detail">{root.detail}</span>}
        {root.strm !== null && placed.length > 0 && (
          <span className="root-items">
            {placed.map((item) => (
              <ItemSegment
                key={`${item.pkg}/${item.query}`}
                connection={connection}
                stream={root.strm ?? ""}
                placed={item}
                lead={false}
                onProblem={onProblem}
              />
            ))}
          </span>
        )}
        <span className="grow" />
        {badgesOf(root.badges)}
        <span className="row-tools">
          <button
            type="button"
            className="row-tool"
            aria-label={`More for ${root.label}`}
            {...tip("More")}
            onClick={(event) => {
              event.stopPropagation()
              const box = event.currentTarget.getBoundingClientRect()
              onMenu({ x: box.left, y: box.bottom })
            }}
          >
            <Glyph d={MORE} />
          </button>
        </span>
      </div>
      {open && (
        <Folder
          branch={root.top}
          depth={0}
          rows={{
            ...rows,
            naming: rows.naming?.root === root.path ? rows.naming : null,
            onMenu: (node, at) => rows.onMenu(node, at, root.path),
          }}
        />
      )}
    </>
  )
}

type Props = { connection: Connection; stream: string; pkg: string; tree: FileTree }

export function FileTreeView({ connection, stream, pkg, tree }: Props) {
  const holder = useRef<HTMLDivElement>(null)
  useTreeKeys(holder)
  const workspace = tree.workspace
  const folding = useAtomValue(foldingAtom(workspace ?? stream))
  const setFolding = useAtomSet(foldingAtom(workspace ?? stream))
  const settingOn = useAtomValue(settingOnAtom(pkg))
  const hidden = tree.hidden === null ? false : settingOn(tree.hidden, false)
  const [selected, setSelected] = useState<string | null>(null)
  const [menu, setMenu] = useState<Menu>()
  const [problem, setProblem] = useState<string>()
  const [relisting, setRelisting] = useState(NOTHING_RELISTED)
  const [revealed, setRevealed] = useState<string | null>(null)
  const [focusing, setFocusing] = useState<string | null>(null)
  const [offer, setOffer] = useState<Offer | null>(null)
  const [naming, setNaming] = useState<Naming | null>(null)
  const keys = useAtomValue(keysAtom)
  const wantedReveal = useAtomValue(revealWantedAtom)
  const wantReveal = useAtomSet(revealWantedAtom)
  const focusedPanel = useAtomValue(focusedPanelAtom)
  const focused = keys.get(focusedPanel ?? "") ?? null
  const dragged = useAtomSet(draggedEntryAtom)
  const actionsFor = useSelectionMenu(connection)
  const roots = tree.roots.map(({ path }) => path)
  const owner = tree.panel ?? stream
  const keepScroll = useKeptScroll(stream, "tree")
  const scale = useTextScale(stream)
  const changed = tree.changed === null ? null : `${pkg}/${tree.changed}`

  useEffect(
    () =>
      connection.listen((message) => {
        if (message._tag === "restarted" && message.value === pkg) setRelisting(everyFolderAgain)
        if (message._tag === "live" && message.strm === stream && message.typ === changed) {
          const { folders } = decodeChanged(message.payload)
          setRelisting((now) => changedIn(now, folders))
        }
      }),
    [connection, stream, pkg, changed],
  )

  const fail = (error: unknown) => setProblem(failure(error))
  const fold = (path: string, root: boolean) => setFolding(foldingFor(toggled(folding, path, root), roots))
  const act = ({ request, payload, strm }: Action) => {
    setProblem(undefined)
    requested({ connection, stream: strm ?? stream }, request, payload).then(setProblem)
  }
  const offered = (path: string, at: Point) => actionsFor(wholeFile(owner, path, pkg), at)

  const openBeside = useContext(OpenBeside)
  const open = (path: string, opening: Opening) => {
    setProblem(undefined)
    openBeside(path, tree.panel, opening)
  }
  const onClick = (node: TreeNode, clicks: number, other: boolean) => {
    setSelected(node.path)
    if (node.branch !== null && node.path !== null) fold(node.path, false)
    else if (node.opens !== null) {
      if (clicks === 1) open(node.opens, { preview: true, other })
    } else if (node.action) act(node.action)
  }
  const onOpen = (node: TreeNode) => {
    if (node.opens !== null) open(node.opens, {})
  }
  const asked = (type: string, payload: Readonly<Record<string, string>>) => {
    setProblem(undefined)
    return answered({ connection, stream }, type, JSON.stringify(payload))
  }
  const openFolder = (path: string, root: boolean) => {
    if (!isOpen(folding, path, root)) fold(path, root)
  }
  const startNew = (kind: "file" | "folder", root: string, folder: string, row: string) => {
    openFolder(row, row === root)
    setNaming({ kind, root, folder })
  }
  const actionsOn = (root: string, path: string, isFolder: boolean, listed: string, changeable?: string) =>
    fileChoices({
      copy: () => void navigator.clipboard.writeText(path).catch(fail),
      reveal: () => void asked(FILE_REVEAL, { path }).catch(fail),
      newFile: () => startNew("file", root, listed, isFolder ? path : parentOf(path)),
      newFolder: () => startNew("folder", root, listed, isFolder ? path : parentOf(path)),
      ...(changeable === undefined
        ? {}
        : {
            rename: () => setNaming({ kind: "rename", root, path, name: changeable, folder: isFolder }),
            trash: () => void asked(FILE_TRASH, { path }).catch(fail),
          }),
    })
  const renamed = (from: string, to: string) => {
    setFolding((now) => movedPaths(now, from, to))
    setSelected(to)
    setFocusing(to)
    for (const panel of panelsInside(keys, from))
      requested({ connection, stream: panel }, FILE_FOLLOW_RENAME, JSON.stringify({ from, to })).then(setProblem)
  }
  const made = (path: string, kind: "file" | "folder") => {
    setSelected(path)
    if (kind === "file") open(path, {})
    else setFocusing(path)
  }
  const onNamed = (name: string) => {
    if (naming === null) return
    setNaming(null)
    if (naming.kind === "rename") {
      const { path } = naming
      asked(FILE_RENAME, { path, name }).then((to) => renamed(path, String(to)), fail)
    } else {
      const { kind, folder } = naming
      asked(kind === "file" ? FILE_NEW_FILE : FILE_NEW_FOLDER, { folder, name }).then(
        (path) => made(String(path), kind),
        fail,
      )
    }
  }
  const onNameCancel = () => {
    if (naming?.kind === "rename") setFocusing(naming.path)
    setNaming(null)
  }
  const onMenu = (node: TreeNode, at: Point, root: string) => {
    const { action, branch, path, opens: file } = node
    if (path === null) return
    setSelected(path)
    const opens: readonly Choice[] = file
      ? [{ label: "Open", run: () => open(file, {}) }]
      : action
        ? [{ label: "Open", run: () => act(action) }]
        : branch
          ? [{ label: isOpen(folding, path, false) ? "Close folder" : "Open folder", run: () => fold(path, false) }]
          : []
    const isFolder = branch !== null
    const listed = branch?.lists ?? parentOf(path)
    const changeable = roots.some((each) => inside(each, path)) ? undefined : node.label
    const files = actionsOn(root, path, isFolder, listed, changeable)
    setMenu({ at, label: node.label, choices: [...opens, ...files, ...removals(path), ...offered(path, at)] })
  }
  const removals = (path: string): readonly Choice[] =>
    isRoot(roots, path) && workspace !== null
      ? [
          {
            label: "Remove from Files",
            description: "Takes the folder out of this workspace's Files, leaving it on disk.",
            run: () => removeFolder(connection, workspace, path).catch(fail),
          },
        ]
      : []
  const onRootMenu = (root: TreeRoot, at: Point) =>
    setMenu({
      at,
      label: root.label,
      choices: [
        ...actionsOn(root.path, root.path, true, root.top.lists ?? root.path),
        ...removals(root.path),
        ...offered(root.path, at),
      ],
    })
  const add = async () => {
    if (workspace === null) return
    setProblem(undefined)
    const folder = await chooseFile("folder")
    if (folder !== null) await addFolder(connection, workspace, folder).catch(fail)
  }
  const addTyped = (folder: string) => {
    if (workspace === null || folder === "") return
    setProblem(undefined)
    addFolder(connection, workspace, folder).catch(fail)
  }
  const hide = () => {
    if (tree.hidden === null) return
    setProblem(undefined)
    settingsSaved(connection, pkg, [{ key: [tree.hidden], value: JSON.stringify(!hidden) }]).then(setProblem)
  }

  const reveal = useEffectEvent((path: string) => {
    if (!within(roots, path)) return
    setFolding((now) => revealedIn(now, roots, path))
    setSelected(path)
    setRevealed(path)
  })
  useEffect(() => {
    if (focused !== null) reveal(focused)
  }, [focused])

  const revealTakingFocus = useEffectEvent((path: string) => {
    reveal(path)
    setFocusing(path)
  })
  const offerFolderFor = useEffectEvent((path: string) => {
    const found = (root: string | null) => setOffer({ path, folder: folderToAdd(path, root) })
    answered({ connection, stream }, GIT_REPO_OF, JSON.stringify({ path })).then(
      (repo) => found(decodeRepo(repo)?.root ?? null),
      () => found(null),
    )
  })
  const revealWanted = useEffectEvent((path: string) => {
    if (within(roots, path)) revealTakingFocus(path)
    else if (workspace !== null) offerFolderFor(path)
  })
  useEffect(() => {
    if (wantedReveal === null) return
    wantReveal(null)
    revealWanted(wantedReveal)
  }, [wantedReveal, wantReveal])
  const offerTaken = offer !== null && within(roots, offer.path) ? offer.path : null
  useEffect(() => {
    if (offerTaken === null) return
    setOffer(null)
    revealTakingFocus(offerTaken)
  }, [offerTaken])
  const addOffered = () => {
    if (offer === null || workspace === null) return
    setProblem(undefined)
    addFolder(connection, workspace, offer.folder).catch(fail)
  }

  const onGone = (paths: readonly string[]) => {
    setFolding((now) => closedGone(now, paths))
    setSelected((now) => selectionKept(now, paths))
  }

  const rows: TreeRows = {
    connection,
    stream,
    folding,
    hidden,
    empty: tree.empty,
    selected,
    relisting,
    revealed,
    focusing,
    onFocused: () => setFocusing(null),
    onClick,
    onOpen,
    onMenu,
    onGone,
    onDragged: dragged,
    naming,
    onNamed,
    onNameCancel,
  }
  return (
    <div className="explorer">
      <div className="find-bar explorer-bar">
        <span className="grow" />
        <Button
          emphasis="quiet"
          size="small"
          icon={<Glyph d={COLLAPSE} />}
          aria-label="Collapse folders"
          title="Collapse folders"
          onClick={() => setFolding(collapsed(roots))}
        />
        {tree.hidden !== null && (
          <Button
            emphasis="quiet"
            size="small"
            icon={<Glyph d={EYE} />}
            aria-label="Show hidden files"
            title={hidden ? "Hide hidden files" : "Show hidden files"}
            aria-pressed={hidden}
            onClick={hide}
          />
        )}
      </div>
      <div ref={keepScroll} className="explorer-scroll" style={scaledStyle(scale)}>
        <div ref={holder} className="tree" role="tree" aria-label={tree.label}>
          {tree.roots.map((root) => (
            <RootView
              key={root.path}
              connection={connection}
              root={root}
              rows={rows}
              onToggle={() => fold(root.path, true)}
              onMenu={(at) => onRootMenu(root, at)}
              onProblem={setProblem}
            />
          ))}
        </div>
        {tree.roots.length === 0 && tree.noRoots !== null && (
          <NoRoots title={tree.noRootsTitle} icon={tree.noRootsIcon} detail={tree.noRoots} />
        )}
        {offer !== null && (
          <RevealOffer path={offer.path} folder={offer.folder} onAdd={addOffered} onDismiss={() => setOffer(null)} />
        )}
        {tree.roots.length === 0 && workspace !== null && tree.noRoots !== null && <NoFolders onAdd={addTyped} />}
        {workspace !== null && (tree.roots.length > 0 || tree.noRoots === null) && (
          <button type="button" className="explorer-add" onClick={() => void add()}>
            <Glyph d={ADD} />
            <span>Add a folder…</span>
          </button>
        )}
      </div>
      {problem && <Problem text={problem} />}
      {changed !== null && (
        <div className="explorer-foot">
          <span className="dot ok" aria-hidden="true" />
          <span>Watching for changes</span>
        </div>
      )}
      {menu && <ChoiceMenu {...menu} onClose={() => setMenu(undefined)} />}
    </div>
  )
}
