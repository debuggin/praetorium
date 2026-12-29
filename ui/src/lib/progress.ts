// Velocity and burn-down, counted from the times at which items were made and changed their state.

export type Counted = { kind: string; state: string; created: number | null; states: [number, string][] }
export type Step = 'hour' | 'day' | 'week'
export type Period = {
  at: number
  opened: number
  done: number
  dropped: number
  /** At its end. */
  left: number
  all: number
  /** It is over, and all of it lies in the time that is known. */
  whole: boolean
}

/** So many items made in one minute were not written one by one: a store was filled from another one. */
export const AT_ONCE = 30
const over = (state: string) => state === 'completed' || state === 'closed'
/** How much of the work is finished and how much is left. What was closed as not needed is neither. */
export function parted(work: { state: string }[]) {
  const done = work.filter(({ state }) => state === 'completed').length
  const left = work.filter(({ state }) => !over(state)).length
  return { done, left, all: done + left }
}

/** Since when the store tells what became of its items: before the first change of a state it only has what was still
    left then, and what was finished until that time is not known. */
export function toldSince(items: Counted[]): number | null {
  let first = Infinity
  for (const { states } of items) for (const [at] of states) first = Math.min(first, at)
  return first === Infinity ? null : first
}

export function startOf(at: number, step: Step) {
  const day = new Date(at)
  // A local setter chooses the earlier occurrence when the same hour comes twice.
  if (step === 'hour') return at - day.getMinutes() * 60_000 - day.getSeconds() * 1000 - day.getMilliseconds()
  day.setHours(0, 0, 0, 0)
  if (step === 'week') day.setDate(day.getDate() - ((day.getDay() + 6) % 7))
  return day.getTime()
}
/** The start of the period that is so many further on, or back. */
export function further(at: number, step: Step, by = 1) {
  if (step === 'hour') return at + by * 3_600_000
  const day = new Date(at)
  day.setDate(day.getDate() + by * (step === 'week' ? 7 : 1))
  return day.getTime()
}

export const byHour = (periods: Period[]) => periods.length > 1 && periods[1].at === further(periods[0].at, 'hour')
/** Without those that came many in one minute. */
function believed<T extends { at: number }>(all: T[]) {
  const minute = ({ at }: T) => Math.floor(at / 60_000)
  const minutes = Map.groupBy(all, minute)
  return all.filter((one) => minutes.get(minute(one))!.length <= AT_ONCE)
}
const openings = <T extends Counted>(work: T[]) => believed(work.flatMap((item) => (item.created ? { item, at: item.created } : [])))
/** When an item ended, and when it was opened again. */
const turns = ({ states }: Counted) => states.filter(([, state], n) => over(state) !== over(states[n - 1]?.[1] ?? ''))

/** When each task was finished: once, at the last time, and only while it still is. What was closed as not needed was not. */
const endings = <T extends Counted>(work: T[], as = 'completed') =>
  believed(work.flatMap((item) => {
    const last = item.state === as && item.states.findLast(([, state]) => state === as)
    return last ? { item, at: last[0] } : []
  }))
const inDay = (now: number) => {
  const today = startOf(now, 'day')
  return ({ at }: { at: number }) => at >= today && at <= now
}
/** The tasks that `pace` counts today, the last one first. */
export function todays<T extends Counted>(items: T[], what: string, now = Date.now()): T[] {
  const work = items.filter((item) => item.kind !== 'epic')
  const all = what === 'finished' ? endings(work) : what === 'opened' ? openings(work) : []
  return all.filter(inDay(now)).sort((a, b) => b.at - a.at).map(({ item }) => item)
}

export type Pace = { /** How many days the usual is taken from; none when no whole day is known. */ days: number; done: Hours; opened: Hours }
/** How many by now, by this hour of a usual day, and both by the hour: today up to now, the usual day to its end. */
export type Hours = { now: number; usual: number; today: number[]; mean: number[] }

/** Position on the same 24-hour clock even on days with fewer or more hours. */
export function hourOfDay(at: number) {
  const date = new Date(at)
  return date.getHours() + (date.getMinutes() * 60_000 + date.getSeconds() * 1000 + date.getMilliseconds()) / 3_600_000
}

/** Today beside the mean of the whole days before it that are known. */
export function pace(items: Counted[], since: number | null, now = Date.now(), days = 7): Pace {
  const work = items.filter((item) => item.kind !== 'epic')
  const today = startOf(now, 'day')
  const before = Array.from({ length: days }, (_, n) => further(today, 'day', -1 - n)).filter((day) => day >= (since ?? now))
  const known = new Set(before)
  const hourNow = hourOfDay(now)
  const hours = (times: { at: number }[]): Hours => {
    const own = times.filter(inDay(now)).map(({ at }) => hourOfDay(at))
    const past = times.filter(({ at }) => known.has(startOf(at, 'day'))).map(({ at }) => hourOfDay(at))
    const by = (all: number[], hour: number) => all.filter((at) => at < hour).length
    const share = (n: number) => (before.length ? n / before.length : 0)
    return {
      now: own.length,
      usual: share(past.filter((at) => at <= hourNow).length),
      today: Array.from({ length: Math.floor(hourNow) + 1 }, (_, hour) => by(own, hour)),
      mean: Array.from({ length: 25 }, (_, hour) => share(by(past, hour))),
    }
  }
  return { days: before.length, done: hours(endings(work)), opened: hours(openings(work)) }
}

/** Period by period from when it is known what became of the items. */
export function course(items: Counted[], step: Step, since: number | null, now = Date.now()): Period[] {
  // What holds others has no work of its own and ends by itself.
  const work = items.filter((item) => item.kind !== 'epic')
  if (!work.length) return []
  const periods: Period[] = []
  const place = new Map<number, Period>()
  for (let at = startOf(Math.min(since ?? now, now), step); at <= now; at = further(at, step)) {
    const period = { at, opened: 0, done: 0, dropped: 0, left: 0, all: 0, whole: at >= (since ?? now) && further(at, step) <= now }
    periods.push(period)
    place.set(at, period)
  }
  const start = periods[0].at
  // Hourly periods are elapsed hours, even where the clock changes by half an hour.
  const of = (at: number) => step === 'hour' ? periods[Math.floor((at - start) / 3_600_000)] : place.get(startOf(at, step))
  const count = (at: number, key: 'left' | 'all', by: number) => ((at < start ? periods[0] : (of(at) ?? periods.at(-1)!))[key] += by)
  for (const item of work) {
    // What came from another store has been there since before its time is known, or since it was moved.
    const made = item.created ?? 0
    count(made, 'all', 1)
    count(made, 'left', 1)
    const all = turns(item)
    // It has ended, and nobody tells when.
    if (over(item.state) !== over(all.at(-1)?.[1] ?? '')) count(made, 'left', -1)
    for (const [at, state] of all) {
      count(at, 'left', over(state) ? -1 : 1)
    }
  }
  for (const { at } of endings(work)) if (at >= start) of(at)!.done++
  for (const { at } of endings(work, 'closed')) if (at >= start) of(at)!.dropped++
  for (const { at } of openings(work)) if (at >= start) of(at)!.opened++
  let [left, all] = [0, 0]
  for (const period of periods) (period.left = left += period.left), (period.all = all += period.all)
  return periods
}

/** What is left, in steps fine enough for a line: by the hour while only a few days are known. */
export const burnDown = (items: Counted[], step: 'day' | 'week', since: number | null, now = Date.now()) =>
  course(items, now - (since ?? now) < 4 * 86_400_000 ? 'hour' : step, since, now)
