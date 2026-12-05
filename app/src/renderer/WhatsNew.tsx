import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useEffect, useState } from "react"
import {
  appWantedAtom,
  featuresAtom,
  featuresSinceAtom,
  hiddenFeaturesAtom,
  noticedFeaturesAtom,
  seenFeaturesAtom,
  settingsDialogAtom,
} from "./atoms.ts"
import { byWhen, type Feature, isSeen, shownEarlier, unnoticed, unseen, withoutHidden } from "./features.ts"
import { useAskAgent } from "./inTerminal.ts"

const WHENS = [
  { name: "today", label: "Today" },
  { name: "week", label: "This week" },
  { name: "earlier", label: "Earlier" },
] as const

export const useUnseenFeatures = () =>
  unseen(useAtomValue(featuresAtom), new Set(useAtomValue(seenFeaturesAtom)), useAtomValue(featuresSinceAtom)).length

export const useNewFeatures = () =>
  unnoticed(
    useAtomValue(featuresAtom),
    new Set(useAtomValue(seenFeaturesAtom)),
    useAtomValue(featuresSinceAtom),
    new Set(useAtomValue(noticedFeaturesAtom)),
  ).length

function Tried({ feature }: { feature: Feature }) {
  const setSeen = useAtomSet(seenFeaturesAtom)
  return (
    <button
      type="button"
      className="btn sm ghost"
      aria-label={`Mark tried: ${feature.title}`}
      onClick={() => setSeen((seen) => [...seen, feature.key])}
    >
      Tried
    </button>
  )
}

function ShowMe({ feature }: { feature: Feature }) {
  const want = useAtomSet(appWantedAtom)
  const openSettings = useAtomSet(settingsDialogAtom)
  const { app, settings } = feature
  if (app) {
    return (
      <button type="button" className="btn sm ghost" aria-label={`Show me: ${feature.title}`} onClick={() => want(app)}>
        Show me
      </button>
    )
  }
  if (settings) {
    return (
      <button
        type="button"
        className="btn sm ghost"
        aria-label={`Show me: ${feature.title}`}
        onClick={() => openSettings({ query: settings })}
      >
        Show me
      </button>
    )
  }
  return null
}

function AskAgent({ feature }: { feature: Feature }) {
  const askAgent = useAskAgent()
  const run = feature.ask ? askAgent(feature.ask) : undefined
  if (!run) return null
  return (
    <button type="button" className="btn sm ghost" aria-label={`Ask your agent: ${feature.title}`} onClick={run}>
      Ask your agent
    </button>
  )
}

function HideEntry({ feature }: { feature: Feature }) {
  const setHidden = useAtomSet(hiddenFeaturesAtom)
  return (
    <button
      type="button"
      className="app-action whats-new-hide"
      aria-label={`Hide ${feature.title}`}
      title="Hide this"
      onClick={() => setHidden((hidden) => [...hidden, feature.key])}
    >
      ×
    </button>
  )
}

function Entry({ feature, fresh }: { feature: Feature; fresh: boolean }) {
  return (
    <div className="whats-new-item">
      <span className="whats-new-title">
        {fresh && <span className="dot info" title="New" />}
        {feature.title}
        <HideEntry feature={feature} />
      </span>
      <span className="whats-new-how">{feature.how}</span>
      <span className="whats-new-actions">
        <ShowMe feature={feature} />
        <AskAgent feature={feature} />
        {fresh && <Tried feature={feature} />}
      </span>
    </div>
  )
}

const localDay = () => new Date().toLocaleDateString("sv")

export function WhatsNewApp() {
  const every = useAtomValue(featuresAtom)
  const hidden = useAtomValue(hiddenFeaturesAtom)
  const setHidden = useAtomSet(hiddenFeaturesAtom)
  const features = withoutHidden(every, new Set(hidden))
  const hiddenCount = every.length - features.length
  const seen = new Set(useAtomValue(seenFeaturesAtom))
  const since = useAtomValue(featuresSinceAtom)
  const setNoticed = useAtomSet(noticedFeaturesAtom)
  const keys = JSON.stringify(features.map(({ key }) => key))
  useEffect(() => setNoticed(JSON.parse(keys)), [keys, setNoticed])
  const [allEarlier, setAllEarlier] = useState(false)
  const when = byWhen(features, localDay())
  const earlier = shownEarlier(when.earlier, allEarlier)
  const entries = (list: readonly Feature[]) =>
    list.map((feature) => <Entry key={feature.key} feature={feature} fresh={!isSeen(feature, seen, since)} />)
  return (
    <div className="whats-new">
      {WHENS.filter(({ name }) => when[name].length > 0).map(({ name, label }) => (
        <section key={name} className="whats-new-day" aria-label={label}>
          <h4 className="whats-new-date">{label}</h4>
          {entries(name === "earlier" ? earlier.shown : when[name])}
          {name === "earlier" && earlier.hidden > 0 && (
            <button type="button" className="btn sm ghost whats-new-more" onClick={() => setAllEarlier(true)}>
              Show {earlier.hidden} more
            </button>
          )}
        </section>
      ))}
      {when.developers.length > 0 && (
        <details className="whats-new-developers">
          <summary>For Mozaic developers ({when.developers.length})</summary>
          {entries(when.developers)}
        </details>
      )}
      {hiddenCount > 0 && (
        <button type="button" className="btn sm ghost whats-new-more" onClick={() => setHidden([])}>
          Show {hiddenCount} hidden
        </button>
      )}
    </div>
  )
}

export function MarkAllSeen() {
  const setSeen = useAtomSet(seenFeaturesAtom)
  const features = useAtomValue(featuresAtom)
  const fresh = useUnseenFeatures()
  if (fresh === 0) return null
  return (
    <button type="button" className="btn sm ghost" onClick={() => setSeen(features.map(({ key }) => key))}>
      Mark all seen
    </button>
  )
}
