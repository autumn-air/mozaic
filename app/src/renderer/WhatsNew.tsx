import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useEffect } from "react"
import {
  appWantedAtom,
  featuresAtom,
  featuresSinceAtom,
  noticedFeaturesAtom,
  seenFeaturesAtom,
  settingsDialogAtom,
} from "./atoms.ts"
import { byDate, type Feature, isSeen, unnoticed, unseen } from "./features.ts"

const dayName = (date: string) =>
  new Date(`${date}T12:00`).toLocaleDateString(undefined, { weekday: "short", month: "short", day: "numeric" })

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

export function WhatsNewApp() {
  const features = useAtomValue(featuresAtom)
  const seen = new Set(useAtomValue(seenFeaturesAtom))
  const since = useAtomValue(featuresSinceAtom)
  const setNoticed = useAtomSet(noticedFeaturesAtom)
  const keys = JSON.stringify(features.map(({ key }) => key))
  useEffect(() => setNoticed(JSON.parse(keys)), [keys, setNoticed])
  return (
    <div className="whats-new">
      {byDate(features).map(({ date, features }) => (
        <section key={date} className="whats-new-day" aria-label={dayName(date)}>
          <h4 className="whats-new-date">{dayName(date)}</h4>
          {features.map((feature) => (
            <div key={feature.key} className="whats-new-item">
              <span className="whats-new-title">
                {!isSeen(feature, seen, since) && <span className="dot info" title="New" />}
                {feature.title}
                <span className="type-tag">{feature.area}</span>
              </span>
              <span className="whats-new-how">{feature.how}</span>
              <span className="whats-new-actions">
                <ShowMe feature={feature} />
                {!isSeen(feature, seen, since) && <Tried feature={feature} />}
              </span>
            </div>
          ))}
        </section>
      ))}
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
