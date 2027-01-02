import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { Fragment, isValidElement, type ReactNode, useContext, useMemo, useState } from "react"
import type { Action, Asked, Block, Card, SectionHeading, Sent, Undo } from "../generated/mozaic_ui.ts"
import { ActivityView } from "./ActivityView.tsx"
import { AskButton, BUSY } from "./AskButton.tsx"
import { type ActionFailure, failedIn, failureAfter, failureKey, placedBeside } from "./actionFailure.ts"
import { lookOf } from "./actionLook.tsx"
import { ActionNotes } from "./actionNotes.ts"
import { actionName, confirmed, questionParts } from "./alerts.ts"
import { appKey } from "./apps.ts"
import { openAskKey } from "./askKey.ts"
import { appPopoverAtom, appWantedAtom, sectionContentAtom, shownWhileAtom } from "./atoms.ts"
import { BarView } from "./BarView.tsx"
import { BoardView } from "./BoardView.tsx"
import { BreadcrumbsView } from "./Breadcrumbs.tsx"
import { buttonRun } from "./buttons.ts"
import { CardView, EventView } from "./CardView.tsx"
import { ChartView } from "./Chart.tsx"
import { ChecklistView } from "./ChecklistView.tsx"
import { ChoiceView } from "./ChoiceView.tsx"
import { CodePlacesView } from "./CodePlacesView.tsx"
import { ConflictView } from "./Conflict.tsx"
import { heldAfter, onRail } from "./cards.ts"
import type { Connection } from "./connection.ts"
import { DiffView } from "./Diff.tsx"
import { EditorBlock } from "./EditorBlock.tsx"
import { EmptyView } from "./EmptyView.tsx"
import { ExcerptView } from "./ExcerptView.tsx"
import { FileTreeView } from "./FileTree.tsx"
import { FilterBar } from "./FilterBar.tsx"
import { FormView } from "./FormView.tsx"
import { besideOthers } from "./facts.ts"
import { counted, EVERYTHING, kept, type Narrowing, narrowsBlock, ofCard, ofEntry } from "./filtering.ts"
import { draftKey } from "./forms.ts"
import { GraphView } from "./GraphView.tsx"
import { Guard } from "./Guard.tsx"
import { useHeld } from "./held.ts"
import { EXTENSIONS_APP, NEW_TERMINAL } from "./hosts.ts"
import { ImageBlock } from "./ImageBlock.tsx"
import { IncludeBlock } from "./IncludeBlock.tsx"
import { ItemView } from "./ItemSegment.tsx"
import { MeterView, ToggleView } from "./KitControls.tsx"
import { BannerView, FactsView, HeaderView, HeadlineView } from "./KitPage.tsx"
import { CodeView, MarkdownView, ProseView } from "./KitProse.tsx"
import { SKETCH } from "./kinds.ts"
import { Button } from "./kit/Button.tsx"
import { ListingView } from "./ListingView.tsx"
import { MadeBarView } from "./MadeBar.tsx"
import { pageLanguage } from "./markdown.ts"
import { askMenuCommand, NEW_TERMINAL_COMMAND } from "./menu.ts"
import { OpenAsk } from "./OpenAsk.tsx"
import { OpenedView } from "./OpenedView.tsx"
import { OptionsView } from "./OptionsView.tsx"
import { OutputView } from "./OutputView.tsx"
import { PagesView } from "./PagesView.tsx"
import { PanelChip } from "./PanelChip.tsx"
import { PickListView } from "./PicksView.tsx"
import { PopoverBlock } from "./PopoverBlock.tsx"
import { Problem } from "./Problem.tsx"
import { ProgressView } from "./ProgressView.tsx"
import { pageSpans, pagesKey } from "./pages.ts"
import { merged, type Placed } from "./places.ts"
import { BLOCK_STOPPED } from "./problems.ts"
import { isProseField } from "./prose.ts"
import { answered, argued, failure as reasonOf, requested } from "./requests.ts"
import { labelAt } from "./rowTime.ts"
import { SectionView } from "./SectionView.tsx"
import { ShortcutView } from "./Shortcut.tsx"
import { StatsView } from "./StatsView.tsx"
import { StepsView } from "./StepsView.tsx"
import { StoredBlocks } from "./StoredBlocks.tsx"
import { foldedAfter, sectionOccurrence, sectionRole } from "./section.ts"
import type { Chose } from "./settled.ts"
import { TableView } from "./Table.tsx"
import { TabsView, tabId } from "./TabsView.tsx"
import { TreeView } from "./TreeView.tsx"
import { relayed, settled } from "./trustRelay.ts"
import { UndoNotice } from "./UndoNotice.tsx"
import { type Offer, UndoOffers } from "./undo.ts"
import { useSelecting, waitsForSelect } from "./useSelecting.ts"
import { useWindowRequest } from "./useWindowRequest.ts"
import { WebView } from "./WebView.tsx"
import { bringsExtensionsForward } from "./windowRequests.ts"

type Offered = { readonly undo: Undo; readonly strm: string; readonly at: number }

type Props = {
  connection: Connection
  stream: string
  pkg: string
  blocks: readonly Block[]
  className?: string
  marks?: string
  onChoose?: Chose
}

export function KitBlocks({
  connection,
  stream,
  pkg,
  blocks,
  className = "offered",
  marks,
  onChoose = () => {},
}: Props) {
  const [problem, setProblem] = useState<string>()
  const [failure, setFailure] = useState<ActionFailure>()
  const [pending, setPending] = useState<string>()
  const [narrowing, setNarrowing] = useState<Narrowing>(EVERYTHING)
  const language = useMemo(() => pageLanguage(blocks), [blocks])
  const narrowed = (at: number) => narrowsBlock(blocks, at)
  const filtered = blocks.flatMap((block, at) => {
    if (!narrowed(at)) return []
    if (block._tag === "listing") return block.entries.map(ofEntry)
    if (block._tag === "board") return block.columns.flatMap(({ cards }) => cards.map(ofCard))
    return []
  })
  const windowRequest = useWindowRequest(connection, setProblem)
  const setWanted = useAtomSet(appWantedAtom)
  const setPopover = useAtomSet(appPopoverAtom)
  const bringExtensionsForward = () => {
    setPopover(null)
    setWanted(appKey(EXTENSIONS_APP))
  }
  const [offered, setOffered] = useState<Offered>()
  const selects = useSelecting(blocks)
  const outer = useContext(UndoOffers)
  const offer: Offer = outer ?? ((undo, strm) => setOffered((before) => ({ undo, strm, at: (before?.at ?? 0) + 1 })))
  const act = async (action: Action, form = false): Promise<boolean> => {
    const { label, request, payload, strm, confirm: question } = action
    const key = failureKey(action, form)
    const retrying = () => void act(action, form)
    const relay = relayed(request, payload)
    if (relay !== null) {
      const sketch = { connection, stream: strm ?? stream }
      setProblem(undefined)
      setPending(label)
      const runs = await settled(relay, (to, body) => answered(sketch, to, body)).catch((error: unknown) => {
        setProblem(reasonOf(error))
        return false
      })
      setPending(undefined)
      if (!runs) return false
      return act({ ...action, request: relay.request, payload: relay.payload, strm: relay.strm }, form)
    }
    if (request === NEW_TERMINAL) {
      askMenuCommand(NEW_TERMINAL_COMMAND)
      return true
    }
    if (question !== null) {
      const { title, detail } = questionParts(question)
      if (!(await confirmed(title, detail, actionName(label)))) return false
    }
    setProblem(undefined)
    if (windowRequest(request, payload)) return true
    setPending(label)
    return requested({ connection, stream: strm ?? stream }, request, payload, offer).then((failed) => {
      setPending(undefined)
      setFailure((before) => failureAfter(before, key, form, failed, retrying))
      if (failed === undefined && bringsExtensionsForward(pkg, request)) bringExtensionsForward()
      return failed === undefined
    })
  }
  const keep = (request: string, payload: string, strm: string | null) =>
    requested({ connection, stream: strm ?? stream }, request, payload, offer).then((failed) => {
      setProblem(failed)
      return failed === undefined
    })
  const renamed = (asked: Asked, text: string) => keep(asked.request, merged(asked.payload, asked.field, text), null)
  const submit = ({ request, payload }: Sent) => {
    setProblem(undefined)
    return requested({ connection, stream }, `${pkg}/${request}`, payload, offer).then((failed) => {
      setProblem(failed)
      return failed === undefined
    })
  }
  const send = (sent: Sent) => {
    submit(sent)
  }
  const sentWith = ({ request, payload }: Sent, added: Record<string, unknown>) =>
    submit({ request, payload: argued(payload, JSON.stringify(added)) })
  const chooser = ({ sent }: { readonly sent: Sent | null }): Chose =>
    sent === null ? onChoose : (chosen) => sentWith(sent, { chosen })
  const storedBefore = (at: number) => blocks.slice(0, at).filter((earlier) => earlier._tag === "stored").length
  const noted = (actions: readonly Action[]) =>
    failure !== undefined && failedIn(failure, actions) ? (
      <Problem text={failure.text} onRetry={failure.retry} onClose={() => setFailure(undefined)} />
    ) : null
  const drawBlock = (block: Block, at: number) => {
    const key = `${block._tag}:${at}`
    if (block._tag === "stored")
      return (
        <StoredBlocks
          key={`stored:${storedBefore(at)}`}
          connection={connection}
          stream={stream}
          pkg={pkg}
          stored={block}
          marks={marks === undefined ? undefined : `${marks}${at}/`}
        />
      )
    if (block._tag === "heading")
      return (
        <h3 key={key} className="role-section">
          {block.value}
        </h3>
      )
    if (block._tag === "markdown") return <MarkdownView key={key} text={block.value} language={language} />
    if (block._tag === "code") return <CodeView key={key} code={block} />
    if (block._tag === "tabs") return <TabsView key={key} tabs={block} onChoose={chooser(block)} />
    if (block._tag === "table")
      return (
        <TableView
          selecting={selects.of(at)}
          key={key}
          table={block}
          memory={`${stream}\n${block.columns.join("\n")}`}
          onAct={(action) => act(action, true)}
        />
      )
    if (block._tag === "output") return <OutputView key={key} output={block} stream={stream} />
    if (block._tag === "prose")
      return (
        <ProseView key={key} connection={connection} stream={stream} pkg={pkg} prose={block} onProblem={setProblem} />
      )
    if (block._tag === "diff") return <DiffView key={key} diff={block} />
    if (block._tag === "steps")
      return <StepsView key={key} connection={connection} stream={stream} pkg={pkg} steps={block} />
    if (block._tag === "toggle") return <ToggleView key={key} toggle={block} onSend={send} />
    if (block._tag === "picks")
      return (
        <PickListView
          key={key}
          id={`${stream}:${key}`}
          list={block}
          onSend={(values) => sentWith(block.sent, { values })}
        />
      )
    if (block._tag === "meter") return <MeterView key={key} meter={block} />
    if (block._tag === "graph") return <GraphView key={key} graph={block} onAct={act} />
    if (block._tag === "web")
      return (
        <div key={key} className="kit-web">
          <WebView connection={connection} stream={stream} pkg={pkg} page={block} block={key} />
        </div>
      )
    if (block._tag === "activity")
      return <ActivityView key={`${key}:${block.pkg}:${block.shows}`} connection={connection} activity={block} />
    if (block._tag === "terminal")
      return (
        <p key={key} className="hint">
          A terminal shows only as a panel of its own.
        </p>
      )
    if (block._tag === "editor")
      return <EditorBlock key={key} connection={connection} stream={stream} pkg={pkg} editor={block} />
    if (block._tag === "text")
      return (
        <p key={key} className="hint">
          {block.value}
        </p>
      )
    if (block._tag === "row") {
      return (
        <div key={key} className="offered-row">
          <span className={`dot ${block.tone ?? "idle"}`} aria-hidden="true" />
          <span className="grow">{labelAt(block.label, block.at)}</span>
          {block.detail && <span className="hint">{block.detail}</span>}
          {block.panel && <PanelChip connection={connection} panel={block.panel} onProblem={setProblem} />}
        </div>
      )
    }
    if (block._tag === "filter")
      return (
        <FilterBar
          key={key}
          filter={block}
          chips={counted(block, filtered, narrowing.text)}
          narrowing={narrowing}
          onNarrow={setNarrowing}
          onSend={act}
        />
      )
    if (block._tag === "listing")
      return (
        <ListingView
          key={key}
          connection={connection}
          stream={stream}
          pkg={pkg}
          listing={block}
          keep={narrowed(at) ? (entry) => kept(narrowing)(ofEntry(entry)) : undefined}
          searching={narrowed(at) && narrowing.text.trim() !== ""}
          onAct={act}
          onBulk={(action) => act(action, true)}
          selecting={selects.of(at)}
          onProblem={setProblem}
        />
      )
    if (block._tag === "board")
      return (
        <BoardView
          key={key}
          connection={connection}
          stream={stream}
          pkg={pkg}
          board={block}
          keep={narrowed(at) ? (card) => kept(narrowing)(ofCard(card)) : undefined}
          onAct={act}
          onProblem={setProblem}
        />
      )
    if (block._tag === "tree")
      return <TreeView key={key} connection={connection} stream={stream} pkg={pkg} tree={block} onAct={act} />
    if (block._tag === "fileTree")
      return <FileTreeView key={key} connection={connection} stream={stream} pkg={pkg} tree={block} />
    if (block._tag === "choice") return <ChoiceView key={key} choice={block} onChoose={chooser(block)} />
    if (block._tag === "form")
      return (
        <Fragment key={key}>
          <FormView
            draft={draftKey(stream, key, block)}
            form={block}
            pending={pending}
            onAct={(action) => act(action, true)}
            answering={{ connection, stream }}
          />
          {noted(block.buttons)}
        </Fragment>
      )
    if (block._tag === "menu")
      return (
        <span key={key} className="kit-item">
          <ItemView connection={connection} stream={stream} pkg={pkg} item={block} onProblem={setProblem} />
        </span>
      )
    if (block._tag === "made")
      return (
        <MadeBarView
          key={key}
          connection={connection}
          made={block}
          pending={pending}
          onAct={act}
          onProblem={setProblem}
        />
      )
    if (block._tag === "popover")
      return <PopoverBlock key={key} connection={connection} stream={stream} pkg={pkg} popover={block} />
    if (block._tag === "include")
      return <IncludeBlock key={key} connection={connection} stream={stream} include={block} />
    if (block._tag === "image")
      return <ImageBlock key={key} connection={connection} stream={stream} pkg={pkg} image={block} />
    if (block._tag === "opened")
      return <OpenedView key={key} connection={connection} stream={stream} pkg={pkg} opened={block} />
    if (block._tag === "progress")
      return <ProgressView key={key} connection={connection} stream={stream} pkg={pkg} progress={block} />
    if (block._tag === "split" || block._tag === "pages" || block._tag === "group") return null
    if (block._tag === "headline")
      return (
        <HeadlineView
          key={key}
          connection={connection}
          stream={stream}
          pkg={pkg}
          headline={block}
          pending={pending}
          onAct={act}
          onProblem={setProblem}
        />
      )
    if (block._tag === "card") return carded(block, at, [], 0)
    if (block._tag === "section") return sectioned(block, at, [], 0)
    if (block._tag === "bar") return <BarView key={key} bar={block} />
    if (block._tag === "checklist") return <ChecklistView key={key} checklist={block} />
    if (block._tag === "empty") return <EmptyView key={key} empty={block} pending={pending} onAct={act} />
    if (block._tag === "codePlaces") return <CodePlacesView key={key} places={block.places} stream={stream} />
    if (block._tag === "stats") return <StatsView key={key} stats={block.value} />
    if (block._tag === "excerpt") return <ExcerptView key={key} excerpt={block} stream={stream} />
    if (block._tag === "options")
      return (
        <OptionsView
          key={key}
          connection={connection}
          stream={stream}
          pkg={pkg}
          options={block}
          onChoose={chooser(block)}
        />
      )
    if (block._tag === "event") return <EventView key={key} event={block} />
    if (block._tag === "header")
      return (
        <HeaderView
          key={key}
          connection={connection}
          stream={stream}
          pkg={pkg}
          header={block}
          pending={pending}
          onRename={renamed}
          onAct={act}
          onProblem={setProblem}
        />
      )
    if (block._tag === "banner") return <BannerView key={key} banner={block} pending={pending} onAct={act} />
    if (block._tag === "facts")
      return besideOthers(block) ? (
        <div key={key} className="kit-facts-grid">
          <FactsView facts={block} stream={stream} block={key} pending={pending} onAct={act} />
        </div>
      ) : (
        <FactsView key={key} facts={block} stream={stream} block={key} pending={pending} onAct={act} />
      )
    if (block._tag === "primary") {
      const busy = pending === block.label
      return (
        <Fragment key={key}>
          <Button
            {...lookOf(block, "primary")}
            size="small"
            disabled={busy}
            aria-busy={busy}
            onClick={() => act(block)}
          >
            {busy ? BUSY : block.label}
          </Button>
          {noted([block])}
        </Fragment>
      )
    }
    if (block._tag === "back") {
      const busy = pending === block.label
      return (
        <Fragment key={key}>
          <Button emphasis="quiet" size="small" data-back disabled={busy} aria-busy={busy} onClick={() => act(block)}>
            ‹ {block.label}
          </Button>
          {noted([block])}
        </Fragment>
      )
    }
    if (block._tag === "ask") {
      const { request, payload, field, placeholder } = block.asked
      if (block.openLines !== null)
        return (
          <OpenAsk
            key={openAskKey(request, payload)}
            label={block.label}
            placeholder={placeholder}
            lines={block.openLines}
            initial={block.openText ?? ""}
            draft={block.draft === true}
            onKeep={(text) => keep(request, merged(payload, field, text), block.strm)}
          />
        )
      return (
        <AskButton
          key={key}
          label={block.label}
          placeholder={placeholder}
          emphasis={block.emphasis ?? undefined}
          busy={pending === block.label}
          lines={isProseField(field)}
          onSend={(text) =>
            act({
              label: block.label,
              request,
              payload: merged(payload, field, text),
              strm: block.strm,
              confirm: null,
              emphasis: null,
              icon: null,
              hint: null,
            })
          }
        />
      )
    }
    if (block._tag === "conflict") return <ConflictView key={key} conflict={block} onAct={act} />
    if (block._tag === "breadcrumbs") return <BreadcrumbsView key={key} crumbs={block.value} onAct={act} />
    if (block._tag === "chart") return <ChartView key={key} chart={block} />
    if (block._tag === "shortcut") return <ShortcutView key={key} keys={block.value} />
    if (block._tag === "caption")
      return (
        <p key={key} className="kit-caption">
          {block.value}
        </p>
      )
    const busy = pending === block.label
    return (
      <Fragment key={key}>
        <Button
          {...lookOf(block, "secondary")}
          size="small"
          disabled={busy}
          aria-busy={busy}
          onClick={() => act(block)}
        >
          {busy ? BUSY : block.label}
        </Button>
        {noted([block])}
      </Fragment>
    )
  }
  const marked = (at: number, key: string, node: ReactNode) =>
    marks === undefined ? (
      node
    ) : (
      <Fragment key={key}>
        <span className="kit-block-mark" data-block={`${marks}${at}`} hidden />
        {node}
      </Fragment>
    )
  const draw = (block: Block, at: number) => {
    const drawnBlock = drawBlock(block, at)
    if (drawnBlock === null) return null
    const key = isValidElement(drawnBlock) ? drawnBlock.key : `${block._tag}:${at}`
    return marked(
      at,
      `mark:${key}`,
      <Guard key={key} title={BLOCK_STOPPED}>
        {drawnBlock}
      </Guard>,
    )
  }
  const carded = (card: Card, at: number, held: readonly Block[], depth: number) =>
    marked(
      at,
      `mark:card:${at}`,
      <CardView key={`card:${at}`} card={card} pending={pending} onAct={act}>
        {drawn(held, at + 1, depth)}
      </CardView>,
    )
  const sectioned = (section: SectionHeading, at: number, held: readonly Block[], depth: number) =>
    marked(
      at,
      `mark:section:${at}`,
      <SectionView
        key={`section:${at}`}
        connection={connection}
        stream={stream}
        pkg={pkg}
        onProblem={setProblem}
        section={section}
        occurrence={sectionOccurrence(blocks, at)}
        role={sectionRole(depth)}
        folded={section.folds !== null}
        pending={pending}
        onAct={act}
        onCheck={submit}
        onRename={renamed}
        onChoose={section.sort === null ? onChoose : chooser(section.sort)}
        selecting={waitsForSelect(blocks[at + 1]) ? selects.of(at + 1) : undefined}
      >
        {drawn(held, at + 1, depth + 1)}
      </SectionView>,
    )
  const drawn = (part: readonly Block[], from: number, depth = 0): ReactNode[] => {
    const out: ReactNode[] = []
    let cards: ReactNode[] = []
    let railed: ReactNode[] = []
    const laid = (at: number) => {
      if (cards.length > 0)
        out.push(
          <div key={`facts:${at}`} className="kit-facts-grid">
            {cards}
          </div>,
        )
      cards = []
    }
    const railLaid = (at: number) => {
      if (railed.length > 0)
        out.push(
          <div key={`rail:${at}`} className="kit-timeline">
            {railed}
          </div>,
        )
      railed = []
    }
    for (let index = 0; index < part.length; index++) {
      const block = part[index] as Block
      const at = from + index
      if (block._tag === "facts" && besideOthers(block)) {
        railLaid(at)
        cards.push(
          <FactsView
            key={`facts:${at}`}
            facts={block}
            stream={stream}
            block={`facts:${at}`}
            pending={pending}
            onAct={act}
          />,
        )
        continue
      }
      laid(at)
      const held = block._tag === "card" ? heldAfter(block, part, index) : 0
      const holding = part.slice(index + 1, index + 1 + held)
      if (onRail(block)) {
        railed.push(block._tag === "card" ? carded(block, at, holding, depth) : draw(block, at))
        index += held
        continue
      }
      railLaid(at)
      if (block._tag === "group") {
        const grouped = heldAfter(block, part, index)
        out.push(
          <div key={`group:${at}`} className="kit-group" data-arrangement={block.arrangement}>
            {drawn(part.slice(index + 1, index + 1 + grouped), at + 1, depth)}
          </div>,
        )
        index += grouped
        continue
      }
      const buttons = buttonRun(part, index)
      if (buttons > 1) {
        out.push(
          <div key={`buttons:${at}`} className="kit-buttons">
            {part.slice(index, index + buttons).map((each, offset) => draw(each, at + offset))}
          </div>,
        )
        index += buttons - 1
        continue
      }
      if (block._tag === "card") {
        out.push(carded(block, at, holding, depth))
        index += held
        continue
      }
      if (block._tag === "section") {
        const folded = foldedAfter(block, part, index)
        out.push(sectioned(block, at, part.slice(index + 1, index + 1 + folded), depth))
        index += folded
        continue
      }
      if (block._tag === "pages") {
        const spans = pageSpans(block, part, index)
        const last = spans.at(-1)
        if (last !== undefined)
          out.push(
            <PagesView key={pagesKey(blocks, at)} pages={block} count={spans.length}>
              {(shown) => {
                const [first, end] = spans[shown] ?? last
                return drawn(part.slice(first, end), from + first, depth)
              }}
            </PagesView>,
          )
        index = (last?.[1] ?? index + 1) - 1
        continue
      }
      out.push(draw(block, at))
    }
    laid(from + part.length)
    railLaid(from + part.length)
    return out
  }
  const column = (from: number, to: number) => {
    const part = blocks.slice(from, to)
    const tabsAt = part.findIndex((block) => block._tag === "tabs")
    const tabs = part[tabsAt]
    if (tabs?._tag !== "tabs") return drawn(part, from)
    return (
      <>
        {drawn(part.slice(0, tabsAt), from)}
        <TabsView tabs={tabs} onChoose={chooser(tabs)} />
        <div role="tabpanel" className="kit-tabpanel" aria-labelledby={tabId(tabs.label, tabs.chosen)}>
          {drawn(part.slice(tabsAt + 1), from + tabsAt + 1)}
        </div>
      </>
    )
  }
  const splitAt = blocks.findIndex((block) => block._tag === "split")
  const divider = blocks[splitAt]
  return (
    <UndoOffers.Provider value={offer}>
      <ActionNotes.Provider value={noted}>
        <div
          ref={selects.root}
          tabIndex={-1}
          {...selects.escapes}
          className={divider ? `${className} split` : className}
          data-gated-links={pkg === SKETCH ? stream : undefined}
        >
          {divider?._tag === "split" ? (
            <div className="kit-split" data-chosen={divider.chosen}>
              <div className="split-list">{column(0, splitAt)}</div>
              <div className="split-detail">{column(splitAt + 1, blocks.length)}</div>
            </div>
          ) : (
            column(0, blocks.length)
          )}
          {problem && <Problem text={problem} />}
          {failure && !placedBeside(failure, blocks) && (
            <Problem text={failure.text} onRetry={failure.retry} onClose={() => setFailure(undefined)} />
          )}
          {outer === null && offered && (
            <UndoNotice
              key={offered.at}
              connection={connection}
              stream={offered.strm}
              undo={offered.undo}
              onGone={() => setOffered(undefined)}
            />
          )}
        </div>
      </ActionNotes.Provider>
    </UndoOffers.Provider>
  )
}

type PlacedProps = { connection: Connection; placed: Placed; args: string; className: string }

export function PlacedBlocks({ connection, placed, args, className }: PlacedProps) {
  const watched = useHeld(useAtomValue(sectionContentAtom(placed.stream, `${placed.pkg}/${placed.query}`, args)))
  const shown = useAtomValue(shownWhileAtom(placed.pkg))(placed.shownWhile)
  if (!shown || watched === undefined || !("value" in watched) || watched.value.length === 0) return null
  return (
    <KitBlocks
      connection={connection}
      stream={placed.stream}
      pkg={placed.pkg}
      blocks={watched.value}
      className={className}
    />
  )
}
