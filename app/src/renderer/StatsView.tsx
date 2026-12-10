import type { Stat } from "../generated/mozaic_ui.ts"

export function StatsView({ stats }: { stats: readonly Stat[] }) {
  return (
    <dl className="kit-stats">
      {stats.map(({ label, value, change, tone }) => (
        <div key={label} className="kit-stat">
          <dt className="kit-stat-label">{label}</dt>
          <dd className="kit-stat-value" data-tone={tone ?? undefined}>
            {value}
            {change !== null && <span className="kit-stat-change">{change}</span>}
          </dd>
        </div>
      ))}
    </dl>
  )
}
