import type { Stat } from "../generated/mozaic_ui.ts"
import { Sparkline } from "./Sparkline.tsx"

export function StatsView({ stats }: { stats: readonly Stat[] }) {
  return (
    <dl className="kit-stats">
      {stats.map(({ label, value, change, tone, trend }) => (
        <div key={label} className="kit-stat" data-trend={trend === null || trend.length === 0 ? undefined : true}>
          <dt className="kit-stat-label">{label}</dt>
          <dd className="kit-stat-value" data-tone={tone ?? undefined}>
            {value}
            {change !== null && <span className="kit-stat-change">{change}</span>}
          </dd>
          {trend !== null && trend.length > 0 && (
            <dd className="kit-stat-trend">
              <Sparkline values={trend.map(Number)} tone={tone} />
            </dd>
          )}
        </div>
      ))}
    </dl>
  )
}
