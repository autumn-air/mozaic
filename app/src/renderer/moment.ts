const DAYS = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"]
const MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"]
const DEFAULT_HOUR = 9
const MINUTE = 60_000
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR
const SPANS: Readonly<Record<string, number>> = {
  minute: MINUTE,
  min: MINUTE,
  hour: HOUR,
  hr: HOUR,
  h: HOUR,
  day: DAY,
  week: 7 * DAY,
}

type Clock = { readonly hour: number; readonly minute: number }

const clockOf = (text: string): Clock | null => {
  if (text === "noon") return { hour: 12, minute: 0 }
  if (text === "midnight") return { hour: 0, minute: 0 }
  const found = /^(\d{1,2})(?::(\d{2}))?\s*(am|pm)?$/.exec(text)
  if (found === null) return null
  const [, hours = "", minutes, half] = found
  if (minutes === undefined && half === undefined) return null
  const hour = Number(hours)
  const minute = Number(minutes ?? 0)
  if (minute > 59 || (half === undefined ? hour > 23 : hour < 1 || hour > 12)) return null
  return { hour: half === undefined ? hour : (hour % 12) + (half === "pm" ? 12 : 0), minute }
}

const dayAt = (from: Date, days: number, { hour, minute }: Clock) =>
  new Date(from.getFullYear(), from.getMonth(), from.getDate() + days, hour, minute)

const dated = (year: number, month: number, day: number, clock: Clock): Date | null => {
  const made = new Date(year, month, day, clock.hour, clock.minute)
  return made.getMonth() === month && made.getDate() === day ? made : null
}

const monthOf = (word: string) => {
  const at = MONTHS.indexOf(word.slice(0, 3))
  if (at < 0) return null
  const full = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october"]
  const names = [...full, "november", "december"]
  return names[at]?.startsWith(word) || (word === "sept" && at === 8) ? at : null
}

const spanned = (text: string, now: Date): Date | null => {
  const found = /^in (\d+|an?) (minute|min|hour|hr|h|day|week|month)s?$/.exec(text)
  if (found === null) return null
  const [, amount = "", unit = ""] = found
  const count = /^\d+$/.test(amount) ? Number(amount) : 1
  if (unit === "month")
    return new Date(now.getFullYear(), now.getMonth() + count, now.getDate(), now.getHours(), now.getMinutes())
  return new Date(now.getTime() + count * (SPANS[unit] ?? 0))
}

const splitClock = (text: string): { readonly rest: string; readonly clock: Clock | null } => {
  const whole = clockOf(text)
  if (whole !== null) return { rest: "", clock: whole }
  const words = text.split(" ")
  for (let from = 1; from < words.length; from++) {
    const clock = clockOf(words.slice(from).join(" "))
    if (clock !== null) return { rest: words.slice(0, from).join(" ").replace(/ at$/, ""), clock }
  }
  return { rest: text, clock: null }
}

const weekdayIn = (word: string) => DAYS.findIndex((day) => day === word || day.slice(0, 3) === word)

const named = (rest: string, clock: Clock, given: boolean, now: Date): Date | null => {
  if (rest === "") {
    const today = dayAt(now, 0, clock)
    return today.getTime() > now.getTime() ? today : dayAt(now, 1, clock)
  }
  if (rest === "today") return dayAt(now, 0, clock)
  if (rest === "tomorrow") return dayAt(now, 1, clock)
  if (rest === "next week") return dayAt(now, (1 - now.getDay() + 7) % 7 || 7, clock)
  const [first = "", second] = rest.split(" ")
  const after = first === "next" || first === "this"
  const weekday = weekdayIn(after ? (second ?? "") : first)
  if (weekday < 0 || rest.split(" ").length > (after ? 2 : 1)) return null
  const ahead = (weekday - now.getDay() + 7) % 7
  if (first === "next") return dayAt(now, ahead || 7, clock)
  const soon = dayAt(now, ahead, clock)
  return ahead === 0 && given && soon.getTime() <= now.getTime() ? dayAt(now, 7, clock) : soon
}

const calendar = (rest: string, clock: Clock, now: Date): Date | null => {
  const iso = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(rest)
  if (iso !== null) return dated(Number(iso[1]), Number(iso[2]) - 1, Number(iso[3]), clock)
  const dayFirst = /^(\d{1,2}) ([a-z]+)(?: (\d{4}))?$/.exec(rest)
  const monthFirst = /^([a-z]+) (\d{1,2})(?: (\d{4}))?$/.exec(rest)
  const day = dayFirst?.[1] ?? monthFirst?.[2]
  const month = monthOf(dayFirst?.[2] ?? monthFirst?.[1] ?? "")
  if (day === undefined || month === null) return null
  const year = dayFirst?.[3] ?? monthFirst?.[3]
  if (year !== undefined) return dated(Number(year), month, Number(day), clock)
  const sameYear = dated(now.getFullYear(), month, Number(day), clock)
  if (sameYear !== null && sameYear.getTime() > now.getTime()) return sameYear
  return dated(now.getFullYear() + 1, month, Number(day), clock)
}

export const parsedMoment = (typed: string, now: Date): number | null => {
  const text = typed.trim().toLowerCase().replace(/,/g, " ").replace(/\s+/g, " ")
  if (text === "") return null
  if (text === "now") return now.getTime()
  const span = spanned(text, now)
  if (span !== null) return span.getTime()
  const { rest, clock } = splitClock(text.replace(/^at /, ""))
  const at = clock ?? { hour: DEFAULT_HOUR, minute: 0 }
  const found = named(rest, at, clock !== null, now) ?? calendar(rest, at, now)
  return found?.getTime() ?? null
}

const two = (value: number) => String(value).padStart(2, "0")

const DAY_NAMES = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
const MONTH_NAMES = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]

export const saidDate = (moment: number, now: Date): string => {
  const date = new Date(moment)
  const year = date.getFullYear() === now.getFullYear() ? "" : ` ${date.getFullYear()}`
  const day = `${DAY_NAMES[date.getDay()]} ${date.getDate()} ${MONTH_NAMES[date.getMonth()]}${year}`
  return `${day}, ${two(date.getHours())}:${two(date.getMinutes())}`
}

const counted = (count: number, unit: string) => `${count} ${unit}${count === 1 ? "" : "s"}`

export const saidFromNow = (moment: number, now: Date): string => {
  const gap = moment - now.getTime()
  const size = Math.abs(gap)
  if (size < MINUTE) return "now"
  const amount =
    size < HOUR
      ? counted(Math.round(size / MINUTE), "minute")
      : size < 2 * DAY
        ? counted(Math.round(size / HOUR), "hour")
        : counted(Math.round(size / DAY), "day")
  return gap > 0 ? `in ${amount}` : `${amount} ago`
}

export const boundProblem = (moment: number, min: number | null, max: number | null, now: Date): string | null => {
  if (min !== null && moment < min) return `Too early: ${saidDate(min, now)} is the first`
  if (max !== null && moment > max) return `Too late: ${saidDate(max, now)} is the last`
  return null
}
