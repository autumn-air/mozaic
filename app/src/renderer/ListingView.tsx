import { useAtomValue } from "@effect/atom-react"
import { type CSSProperties, Fragment, type ReactNode, useContext, useState } from "react"
import type { Signal } from "../generated/mozaic_attention.ts"
import type { Action, Asked, ListEntry, Listing } from "../generated/mozaic_ui.ts"
import { lookOf } from "./actionLook.tsx"
import { ActionNotes } from "./actionNotes.ts"
import {
  answer as answered,
  frontAtom,
  keysAtom,
  listed,
  openedAtom,
  panelKindsAtom,
  placedItemsAtom,
  signalsAtom,
  workspaceColorsAtom,
  workspacesAtom,
} from "./atoms.ts"
import { BulkBar } from "./BulkBar.tsx"
import { type Choice, ChoiceMenu } from "./ChoiceMenu.tsx"
import { ClampedDetail } from "./ClampedDetail.tsx"
import type { Point } from "./canvas.ts"
import { closedPanelOf, dismissalOf, offeredOn } from "./closedRow.ts"
import type { Connection } from "./connection.ts"
import { EmptyView } from "./EmptyView.tsx"
import { emptyOf } from "./empty.ts"
import { useEntries } from "./entries.ts"
import { GroupHead, groupShows, useGroupFolds } from "./GroupHead.tsx"
import { groupFolds } from "./groupFolds.ts"
import { byGroup, byWorkspace, showingInFront, toneRank } from "./grouping.ts"
import { useHeld } from "./held.ts"
import { ATTENTION, ROW } from "./hosts.ts"
import { ItemSegment, ItemView } from "./ItemSegment.tsx"
import { NamedIcon } from "./icons.tsx"
import { panelToGoTo, workspaceToReopenIn } from "./inboxTarget.ts"
import { badgesOf } from "./kit/Badge.tsx"
import { Button } from "./kit/Button.tsx"
import { tip } from "./kit/tip.ts"
import { More, useRows } from "./More.tsx"
import { NameField } from "./NameField.tsx"
import { PanelChip, useCurrentWorkspace, useShowPanel } from "./PanelChip.tsx"
import { openWorkspace } from "./panels.ts"
import { itemsIn, merged } from "./places.ts"
import { Unfoldable } from "./RowUnfold.tsx"
import { RunMark } from "./RunMark.tsx"
import { requested } from "./requests.ts"
import { hintOf } from "./rowHint.ts"
import { entryRowClass, rowClass } from "./rowLayout.ts"
import { SelectButton } from "./SelectButton.tsx"
import { placedBefore, useSortable } from "./sortable.ts"
import { TickBox } from "./TickBox.tsx"
import { UndoOffers } from "./undo.ts"
import { useHere } from "./useHere.ts"
import type { Selecting } from "./useSelecting.ts"
import { useTicking } from "./useTicking.ts"

type Props = {
  connection: Connection
  stream: string
  pkg: string
  listing: Listing
  keep?: (entry: ListEntry) => boolean
  searching?: boolean
  onAct: (action: Action) => unknown
  onBulk?: (action: Action) => Promise<boolean>
  selecting?: Selecting | undefined
  onProblem: (problem: string) => void
}

const NO_SIGNALS: readonly Signal[] = []

type Menu = { readonly at: Point; readonly label: string; readonly choices: readonly Choice[] }

type Editing = { readonly asked: Asked; readonly initial: string; readonly renaming: boolean }

type NavProps = Omit<Props, "listing"> & { entry: ListEntry; sort: ReturnType<ReturnType<typeof useSortable>["item"]> }

function NavRow({ connection, stream, pkg, entry, sort, onAct, onProblem }: NavProps) {
  const [editing, setEditing] = useState<Editing | null>(null)
  const [menu, setMenu] = useState<Menu>()
  const offered = useAtomValue(placedItemsAtom)
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const here = useHere(workspaces.find((each) => each.workspace === entry.workspace))
  const colors = useAtomValue(workspaceColorsAtom)
  const color = entry.color ?? (entry.workspace ? colors.get(entry.workspace) : undefined)
  const kinds = useAtomValue(panelKindsAtom)
  const keys = useAtomValue(keysAtom)
  const signals = answered(useAtomValue(signalsAtom)) ?? NO_SIGNALS
  const showPanel = useShowPanel(connection, onProblem)
  const offer = useContext(UndoOffers)
  const current = useCurrentWorkspace()
  const open = (action: Action) => {
    const panel = pkg === ATTENTION ? panelToGoTo(action, signals, { kinds, keys }) : null
    if (panel !== null) return showPanel(panel)
    const home = pkg === ATTENTION ? workspaceToReopenIn(action, signals, workspaces, current) : null
    if (home === null) return onAct(action)
    openWorkspace(connection, home).then(
      () => onAct(action),
      (error: unknown) => onProblem(String(error)),
    )
  }
  const { run, answer } = useEntries({
    connection,
    stream,
    pkg,
    onProblem,
    onAsk: (asked) => setEditing({ asked, initial: "", renaming: false }),
  })
  const rename = () => {
    if (entry.rename) setEditing({ asked: entry.rename, initial: entry.row.label, renaming: true })
  }
  const finish = (text: string) => {
    setEditing(null)
    if (!editing) return
    const { asked, renaming } = editing
    if (!renaming) return answer(asked, text)
    requested({ connection, stream }, asked.request, merged(asked.payload, asked.field, text), offer).then(
      (problem) => {
        if (problem) onProblem(problem)
      },
    )
  }

  if (editing) {
    return (
      <NameField
        initial={editing.initial}
        placeholder={editing.asked.placeholder}
        onDone={finish}
        onCancel={() => setEditing(null)}
      />
    )
  }
  const choices: Choice[] = [
    ...(entry.rename ? [{ label: "Rename", run: rename }] : []),
    ...entry.menu.map((each) => ({ label: each.label, shortcut: each.shortcut, run: () => run(each) })),
  ]
  const place =
    entry.row.panel === null
      ? undefined
      : workspaces.find(({ panels }) => panels.some(({ panel }) => panel === entry.row.panel))?.name
  const closed = closedPanelOf(entry.open, workspaces) !== null
  const dismissal = closed ? dismissalOf(entry.actions) : null
  const actions = offeredOn(entry.actions, closed)
  const hint = hintOf(place, entry.row.detail, entry.row.at, closed)
  const described = hint !== null || entry.badges.length > 0
  const said =
    described && entry.open ? [entry.open.label, ...entry.badges.map(({ text }) => text)].join(", ") : undefined
  return (
    <div className={rowClass(actions.length, pkg === ATTENTION)} data-edge={entry.edge ?? undefined}>
      <button
        type="button"
        className={described ? "flow described" : "flow"}
        aria-label={said}
        aria-description={said === undefined ? undefined : (hint ?? undefined)}
        {...tip(entry.hint)}
        aria-current={entry.current}
        style={color ? ({ "--c": `var(--${color})` } as CSSProperties) : undefined}
        onClick={(event) => {
          if (dismissal !== null) {
            setMenu({
              at: { x: event.clientX, y: event.clientY },
              label: entry.row.label,
              choices: [{ label: dismissal.label, run: () => onAct(dismissal) }],
            })
          } else if (entry.open) open(entry.open)
        }}
        onContextMenu={(event) => {
          if (choices.length === 0) return
          event.preventDefault()
          setMenu({ at: { x: event.clientX, y: event.clientY }, label: entry.row.label, choices })
        }}
        onDoubleClick={(event) => {
          if (event.target instanceof Element && event.target.closest(".name")) rename()
        }}
        {...sort}
      >
        {entry.icon !== null ? (
          <span className="glyph" aria-hidden="true">
            <NamedIcon name={entry.icon} title={entry.row.label} />
          </span>
        ) : (
          entry.glyph && (
            <span className="glyph" aria-hidden="true">
              {entry.glyph}
            </span>
          )
        )}
        {described ? (
          <span className="flow-text">
            <span className="flow-name">
              <span className="name" {...(entry.hint === null ? tip(entry.row.label) : {})}>
                {entry.row.label}
              </span>
              {badgesOf(entry.badges)}
            </span>
            {hint && <ClampedDetail key={hint} text={hint} lines={entry.detailLines} />}
          </span>
        ) : (
          <span className="name" {...(entry.hint === null ? tip(entry.row.label) : {})}>
            {entry.row.label}
          </span>
        )}
      </button>
      {actions.length > 0 && (
        <span className="flow-actions">
          {actions.map((action) => (
            <Button
              key={action.label}
              {...lookOf(action, "secondary")}
              size="small"
              aria-label={`${action.label}: ${entry.row.label}`}
              onClick={() => onAct(action)}
            >
              {action.label}
            </Button>
          ))}
        </span>
      )}
      {entry.workspace && (
        <span className="row-items">
          {itemsIn(offered, ROW).map((placed) => (
            <ItemSegment
              key={`${placed.pkg}/${placed.query}`}
              connection={connection}
              stream={placed.stream}
              args={here}
              placed={placed}
              lead={false}
              compact
              onProblem={onProblem}
            />
          ))}
        </span>
      )}
      {menu && <ChoiceMenu {...menu} onClose={() => setMenu(undefined)} />}
    </div>
  )
}

type EntryProps = Omit<Props, "listing"> & { entry: ListEntry }

export function EntryRow({
  connection,
  stream,
  pkg,
  entry: { row, actions, icon, controls, badges, edge, mark, detailLines },
  onAct,
  onProblem,
}: EntryProps) {
  const underneath = detailLines !== null
  const beside = underneath ? [] : actions
  const links = (underneath ? actions : []).map((action) => (
    <button
      key={action.label}
      type="button"
      className="clamped-link"
      aria-label={`${action.label}: ${row.label}`}
      onClick={() => onAct(action)}
    >
      {action.label}
    </button>
  ))
  return (
    <div className={entryRowClass(icon !== null, beside.length, pkg === ATTENTION)} data-edge={edge ?? undefined}>
      {mark !== null ? (
        <RunMark state={mark} said />
      ) : icon === null ? (
        <span className={`dot ${row.tone ?? "idle"}`} aria-hidden="true" />
      ) : (
        <span className="app-icon" aria-hidden="true">
          <NamedIcon name={icon} title={row.label} />
        </span>
      )}
      <span className="listing-title">
        <span className="flow-name">
          <span className="name" {...tip(row.label)}>
            {row.label}
          </span>
          {badgesOf(badges)}
        </span>
        {row.detail ? (
          <ClampedDetail
            key={row.detail}
            text={row.detail}
            lines={detailLines}
            after={links.length > 0 ? links : undefined}
          />
        ) : (
          links.length > 0 && <span className="clamped-foot">{links}</span>
        )}
        {row.panel && <PanelChip connection={connection} panel={row.panel} onProblem={onProblem} />}
      </span>
      <span className="listing-actions">
        {beside.map((action) => (
          <Button
            key={action.label}
            {...lookOf(action, "secondary")}
            size="small"
            aria-label={`${action.label}: ${row.label}`}
            onClick={() => onAct(action)}
          >
            {action.label}
          </Button>
        ))}
        {controls.map((item) => (
          <ItemView
            key={item.detail ?? item.text}
            connection={connection}
            stream={stream}
            pkg={pkg}
            item={item}
            compact
            onProblem={onProblem}
          />
        ))}
      </span>
    </div>
  )
}

const panelOf = ({ row }: ListEntry) => ({ panel: row.panel })

const rowRank = ({ row }: ListEntry) => toneRank(row.tone)

const entryKey = ({ row, actions }: ListEntry) =>
  [row.label, row.panel, ...actions.map(({ request, payload }) => `${request} ${payload}`)].join("\n")

export function ListingView({
  connection,
  stream,
  pkg,
  listing,
  keep,
  searching = false,
  onAct,
  onBulk,
  selecting,
  onProblem,
}: Props) {
  const folds = useGroupFolds(groupFolds, pkg)
  const keys = listing.entries.flatMap(({ key }) => (key === null ? [] : [key]))
  const sorting = useSortable((key, _zone, before) => {
    if (listing.reorder === null) return
    const order = placedBefore(keys, key, before)
    requested({ connection, stream }, listing.reorder, JSON.stringify({ order })).then((problem) => {
      if (problem) onProblem(problem)
    })
  })
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const opened = useHeld(useAtomValue(openedAtom))
  const current = opened && "value" in opened ? opened.value : null
  const front = useAtomValue(frontAtom)
  const inFront = (entry: ListEntry) => listing.foldInFront && showingInFront(entry.row.panel, front)
  const visible = keep ? listing.entries.filter(keep) : listing.entries
  const shown = visible.filter((entry) => !inFront(entry))
  const showing = visible.filter(inFront)
  const paged = useRows(shown.length, String(searching))
  const windowed = shown.slice(0, paged.shown)
  const inWindow = new Set(windowed)
  const windowedIn = (entries: readonly ListEntry[]) => entries.filter((entry) => inWindow.has(entry))
  const notes = useContext(ActionNotes)
  const waits = listing.selectable?.onRequest === true
  const selectable = waits && selecting?.on !== true ? null : listing.selectable
  const openRows = (entries: readonly ListEntry[]) =>
    entries.filter(({ group }) => !(listing.foldGroups === true && group !== null && folds.closed(group) && !searching))
  const ticking = useTicking(
    selectable === null ? [] : openRows(windowed).flatMap(({ key }) => (key ? [key] : [])),
    selectable === null,
  )
  const ticked = (entry: ListEntry, row: ReactNode) =>
    selectable === null ? (
      row
    ) : (
      <div className="kit-tickrow" data-ticked={(entry.key && ticking.has(entry.key)) || undefined}>
        {entry.key ? (
          <TickBox ticking={ticking} name={entry.key} label={entry.row.label} />
        ) : (
          <span className="kit-tick-space" />
        )}
        <div className="kit-tickrow-body">{row}</div>
      </div>
    )
  const rows = (entries: readonly ListEntry[]) =>
    entries.map((entry) => (
      <Fragment key={entry.key ?? entryKey(entry)}>
        {ticked(
          entry,
          <Unfoldable
            connection={connection}
            stream={stream}
            pkg={pkg}
            label={entry.row.label}
            rowKey={entry.key}
            unfold={entry.unfold}
          >
            {entry.open ? (
              <NavRow
                connection={connection}
                stream={stream}
                pkg={pkg}
                entry={entry}
                sort={sorting.item(entry.key ?? "")}
                onAct={onAct}
                onProblem={onProblem}
              />
            ) : (
              <EntryRow
                connection={connection}
                stream={stream}
                pkg={pkg}
                entry={entry}
                onAct={onAct}
                onProblem={onProblem}
              />
            )}
          </Unfoldable>,
        )}
        {notes(entry.actions)}
      </Fragment>
    ))
  return (
    <div
      className={listing.stacked === true ? "listing stacked" : "listing"}
      {...(listing.reorder === null ? {} : sorting.zone(stream))}
      {...(selectable === null || waits ? {} : ticking.escapes)}
    >
      {waits && selecting !== undefined && !selecting.headed && <SelectButton selecting={selecting} />}
      {selectable !== null && visible.length > 0 && onBulk && (
        <>
          <BulkBar
            bulk={selectable}
            ticking={ticking}
            onSend={onBulk}
            onSent={waits ? selecting?.leave : undefined}
            focused={waits}
          />
          {notes(selectable.actions)}
        </>
      )}
      {visible.length === 0 && listing.empty && <EmptyView empty={emptyOf(listing.empty)} />}
      {listing.grouping === "byGroup"
        ? byGroup(shown, (entry) => entry.group).map(({ group, items }) => {
            const folding = listing.foldGroups === true ? group : null
            return (
              <div key={group ?? ""} className="listing-group">
                {group !== null &&
                  (folding !== null ? (
                    <GroupHead
                      group={folding}
                      count={items.length}
                      closed={folds.closed(group)}
                      searching={searching}
                      onToggle={() => folds.toggle(group)}
                    />
                  ) : (
                    <span className="listing-head group-head">
                      <b>{group}</b>
                      <span className="hint">{items.length}</span>
                    </span>
                  ))}
                {(folding === null || groupShows(folds.closed(folding), searching)) && rows(windowedIn(items))}
              </div>
            )
          })
        : listing.grouping === "byWorkspace"
          ? byWorkspace(shown, panelOf, workspaces, current, rowRank).map(({ workspace, items }) => (
              <div key={workspace?.workspace ?? "elsewhere"} className="listing-group">
                <span className="listing-head">
                  {workspace ? (
                    <>
                      <span className="glyph">{workspace.glyph}</span> <b>{workspace.name}</b>
                    </>
                  ) : (
                    <b>No workspace</b>
                  )}
                  <span className="hint">{items.length}</span>
                </span>
                {rows(windowedIn(items))}
              </div>
            ))
          : rows(windowed)}
      <More hidden={paged.hidden} onMore={paged.grow} />
      {showing.length > 0 && (
        <div className="listing-group in-front">
          <span className="listing-head">
            <b>Already showing in front of you</b>
            <span className="hint">{showing.length}</span>
          </span>
          {rows(showing)}
        </div>
      )}
    </div>
  )
}
