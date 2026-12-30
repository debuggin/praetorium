import assert from 'node:assert/strict'
import { test } from 'node:test'
import { burnDown, byHour, course, hourOfDay, pace, parted, startOf, todays, toldSince } from './progress.ts'
import { lastDays, unknownDays } from './usage.ts'

const at = (day: number, hour = 12) => new Date(2026, 0, day, hour).getTime()
const task = (created: number | null, ...states: [number, string][]) => ({ kind: 'task', state: states.at(-1)?.[1] ?? 'open', created, states })
const of = (items: ReturnType<typeof task>[], now: number, step: 'day' | 'week' = 'day') => course(items, step, toldSince(items), now)

test('work that is added is told apart from work that stands still', () => {
  const items = [task(at(1), [at(1), 'claimed']), task(at(1), [at(2), 'claimed'], [at(3), 'completed']), task(at(3)), task(at(2), [at(3), 'closed'])]
  const periods = of(items, at(4))
  assert.deepEqual(periods.map(({ left, all }) => [left, all]), [[2, 2], [3, 3], [2, 4], [2, 4]])
  assert.deepEqual([periods[2].done, periods[2].dropped, periods[2].opened], [1, 1, 1])
  assert.deepEqual(periods.map((period) => period.whole), [false, true, true, false], 'the first day is known from noon on, the last is not over')
})

test('what is opened again is left again', () => {
  const periods = of([task(at(1), [at(1, 13), 'completed'], [at(2), 'open'])], at(3))
  assert.deepEqual(periods.map((period) => period.left), [0, 1, 1])
})

test('of the time before the first change of a state nothing is told, and no mean is made over it', () => {
  // Items of many days were moved here on the fifth; those that had been finished until then were left behind.
  const items = [task(at(1)), task(at(2)), task(at(3), [at(5, 9), 'claimed'], [at(6, 9), 'completed']), task(null), { ...task(at(2)), state: 'completed' }]
  assert.equal(toldSince(items), at(5, 9))
  assert.deepEqual(of(items, at(6)).map(({ at, left, all }) => [new Date(at).getDate(), left, all]), [[5, 4, 5], [6, 3, 5]])
  assert.equal(pace(items, toldSince(items), at(6)).days, 0)
  assert.equal(pace(items, toldSince(items), at(8)).days, 2)
  assert.equal(toldSince([task(at(1))]), null)
  assert.deepEqual(course([task(at(1))], 'day', null, at(3)).map((period) => [period.left, period.whole]), [[1, false]])
})

test('a landing of 40 tasks in one minute counts in full, as does opening them together', () => {
  const now = at(2, 20)
  const batch = Array.from({ length: 40 }, () => task(at(2, 9), [at(2, 10), 'claimed'], [at(2, 18), 'completed']))
  const items = [task(at(1), [at(1), 'claimed']), ...batch]
  const { done, opened } = pace(items, toldSince(items), now)
  assert.deepEqual([done.now, opened.now], [40, 40])
  assert.deepEqual(todays(items, 'finished', now), batch)
  assert.deepEqual(todays(items, 'opened', now), batch)
  assert.deepEqual(of(items, now).map(p => [p.opened, p.done, p.left]), [[1, 0, 1], [40, 40, 1]])
})

test('a store filled with earlier work starts with a backlog, even on the same day', () => {
  const now = at(2, 20)
  const moved = [task(at(2, 7)), task(at(2, 8), [at(2, 10), 'claimed'], [at(2, 18), 'completed'])]
  const fresh = task(at(2, 10))
  const items = [...moved, fresh]
  const { done, opened } = pace(items, toldSince(items), now)
  assert.deepEqual([done.now, opened.now], [1, 1])
  assert.deepEqual(todays(items, 'opened', now), [fresh])
  assert.deepEqual(todays(items, 'finished', now), [moved[1]])
  assert.deepEqual(of(items, now).map(p => [p.opened, p.done, p.left, p.all]), [[1, 1, 2, 3]])
})

test('a few days are drawn by the hour, more by the day', () => {
  const items = [task(at(1), [at(1, 10), 'claimed'])]
  assert.equal(burnDown(items, 'day', at(1, 10), at(1, 20)).length, 11)
  assert.equal(burnDown(items, 'day', at(1, 10), at(9)).length, 9)
})

test('local days have 23 or 25 hours and a repeated hour has separate counts', () => {
  const zone = process.env.TZ
  try {
    process.env.TZ = 'America/New_York'
    const first = Date.parse('2026-11-01T01:30:00-04:00')
    const second = Date.parse('2026-11-01T01:30:00-05:00')
    const both = burnDown([task(first, [second, 'completed'])], 'day', first, second)
    assert.deepEqual(both.map(({ opened, done, left }) => [opened, done, left]), [[1, 0, 1], [0, 1, 0]])
    assert.equal(startOf(second, 'hour'), second - 30 * 60_000)
    assert.ok(byHour(both))
    const late = Date.parse('2026-11-01T23:45:00-05:00')
    assert.equal(unknownDays(lastDays(late, 2).map((at) => ({ at })), late), 1)
    const spring = Date.parse('2026-03-08T00:00:00-05:00')
    const next = Date.parse('2026-03-09T00:00:00-04:00')
    const days = course([task(spring)], 'day', spring, next)
    assert.equal(days[1].at - days[0].at, 23 * 3_600_000)
    assert.equal(byHour(days), false)
  } finally {
    if (zone === undefined) delete process.env.TZ
    else process.env.TZ = zone
  }
})

test('an epic is no work, and a week begins on Monday', () => {
  assert.deepEqual(of([{ ...task(at(1)), kind: 'epic' }], at(9), 'week'), [])
  assert.equal(new Date(startOf(at(4), 'week')).getDay(), 1)
})

test('today is measured by the same hour of the days before it', () => {
  const done = (day: number, hour: number) => task(at(1, 0), [at(day, hour), 'completed'])
  const items = [done(1, 9), done(2, 9), done(2, 20), done(3, 8), done(3, 9), done(3, 10)]
  const { days, done: told } = pace(items, at(1, 0), at(3, 11))
  assert.equal(days, 2)
  assert.deepEqual([told.now, told.usual], [3, 1])
  assert.deepEqual([told.mean[9], told.mean[10], told.mean[24]], [0, 1, 1.5])
  assert.deepEqual(told.today.slice(8), [0, 1, 2, 3])
  assert.deepEqual(pace([], null, at(3)).done.now, 0)
})

test('a task counts as finished once, at its last ending and while it still is, and the tasks of a number are as many as it says', () => {
  const twice = task(at(1), [at(2, 9), 'completed'], [at(3, 8), 'open'], [at(3, 9), 'completed'])
  const again = task(at(3, 7), [at(3, 8), 'completed'], [at(3, 9), 'open'])
  const items = [twice, again, task(at(3), [at(3, 13), 'completed']), task(at(1), [at(3, 14), 'closed']), { ...twice, kind: 'epic' }, { ...task(at(1)), state: 'completed' }]
  const { done, opened } = pace(items, at(1, 0), at(3, 20))
  assert.deepEqual([done.now, done.mean[24], opened.now], [2, 0, 2])
  assert.deepEqual(todays(items, 'finished', at(3, 20)), [items[2], twice])
  assert.deepEqual(todays(items, 'opened', at(3, 20)), [items[2], again])
})

test('a day of the course has as many done as today says, and what was closed is told apart', () => {
  const twice = task(at(1), [at(2, 9), 'completed'], [at(2, 10), 'open'], [at(2, 11), 'completed'])
  const later = task(at(1), [at(1, 13), 'completed'], [at(2, 10), 'open'], [at(3, 9), 'completed'])
  const items = [twice, later, task(at(1), [at(2, 9), 'completed'], [at(2, 12), 'open']), task(at(1), [at(2, 9), 'closed'])]
  assert.deepEqual(parted(items), { done: 2, left: 1, all: 3 })
  const days = of(items, at(3))
  assert.deepEqual(days.map(({ done, dropped, left }) => [done, dropped, left]), [[0, 0, 3], [1, 1, 2], [1, 0, 1]])
  for (const [n, day] of days.entries()) assert.equal(todays(items, 'finished', at(n + 1, 23)).length, day.done)
})

test('pace compares local clock times even when the clocks change', () => {
  const zone = process.env.TZ
  try {
    process.env.TZ = 'America/New_York'
    const noon = Date.parse('2026-03-08T12:00-04:00')
    const yesterday = Date.parse('2026-03-07T11:30-05:00')
    const spring = pace([task(null, [yesterday, 'completed'])], startOf(yesterday, 'day'), noon)
    const late = Date.parse('2026-11-01T23:30-05:00')
    const autumn = [task(Date.parse('2026-11-01T01:30-04:00')), task(Date.parse('2026-11-01T01:30-05:00')), task(late)]
    const today = pace(autumn, null, late).opened
    const next = pace(autumn, startOf(late, 'day'), Date.parse('2026-11-02T23:30-05:00')).opened
    assert.deepEqual([spring.done.usual, spring.done.today.length, today.today.length], [1, 13, 24])
    assert.deepEqual([hourOfDay(noon), hourOfDay(late)], [12, 23.5])
    assert.deepEqual([today.today[2], today.now, next.mean[2], next.mean[24], next.usual], [2, 3, 2, 3, 3])
  } finally {
    if (zone === undefined) delete process.env.TZ
    else process.env.TZ = zone
  }
})
