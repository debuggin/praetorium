// Velocity and burn-down, counted from the times at which items were made and changed their state.

export type Counted = { kind: string; state: string; created: number | null; states: [number, string][] }
export type Period = { at: number; opened: number; done: number; dropped: number; left: number; all: number }
export type Course = { periods: Period[]; /** Items whose making or end has no time that can be believed. */ unknown: number; counted: number }

/** So many items made in one minute were not written one by one: a store was filled from another one. */
export const AT_ONCE = 30
const over = (state: string) => state === 'completed' || state === 'closed'

export function startOf(at: number, step: 'day' | 'week') {
  const day = new Date(at)
  day.setHours(0, 0, 0, 0)
  if (step === 'week') day.setDate(day.getDate() - ((day.getDay() + 6) % 7))
  return day.getTime()
}
function next(at: number, step: 'day' | 'week') {
  const day = new Date(at)
  day.setDate(day.getDate() + (step === 'week' ? 7 : 1))
  return day.getTime()
}

export function course(items: Counted[], step: 'day' | 'week', now = Date.now()): Course {
  // What holds others has no work of its own and ends by itself.
  const work = items.filter((item) => item.kind !== 'epic')
  const minutes = new Map<number, number>()
  const minute = (at: number) => Math.floor(at / 60_000)
  for (const { created } of work) if (created) minutes.set(minute(created), (minutes.get(minute(created)) ?? 0) + 1)
  const known = work.filter(({ created, state, states }) => {
    if (!created || minutes.get(minute(created))! > AT_ONCE) return false
    return !over(state) || over(states.at(-1)?.[1] ?? '')
  })
  const unknown = work.length - known.length
  if (!known.length) return { periods: [], unknown, counted: 0 }
  const periods: Period[] = []
  const place = new Map<number, Period>()
  for (let at = startOf(Math.min(...known.map((item) => item.created!)), step); at <= now; at = next(at, step)) {
    const period = { at, opened: 0, done: 0, dropped: 0, left: 0, all: 0 }
    periods.push(period)
    place.set(at, period)
  }
  const change = new Map(periods.map((period) => [period, 0]))
  for (const { created, states } of known) {
    const count = (at: number, left: number, then?: (period: Period) => void) => {
      const period = place.get(startOf(at, step))
      if (period) change.set(period, change.get(period)! + left), then?.(period)
    }
    count(created!, 1, (period) => period.opened++)
    let ended = false
    for (const [at, state] of states) {
      if (over(state) === ended) continue
      ended = !ended
      count(at, ended ? -1 : 1, (period) => ended && (state === 'completed' ? period.done++ : period.dropped++))
    }
  }
  let [left, all] = [0, 0]
  for (const period of periods) {
    left += change.get(period)!
    all += period.opened
    period.left = left
    period.all = all
  }
  return { periods, unknown, counted: known.length }
}
