import assert from 'node:assert/strict'
import { test } from 'node:test'
import { AT_ONCE, course, startOf } from './progress.ts'

const at = (day: number, hour = 12) => new Date(2026, 0, day, hour).getTime()
const task = (created: number | null, ...states: [number, string][]) => ({ kind: 'task', state: states.at(-1)?.[1] ?? 'open', created, states })

test('work that is added is told apart from work that stands still', () => {
  const items = [task(at(1)), task(at(1), [at(2), 'claimed'], [at(3), 'completed']), task(at(3)), task(at(2), [at(3), 'closed'])]
  const { periods, unknown } = course(items, 'day', at(4))
  assert.equal(unknown, 0)
  assert.deepEqual(periods.map(({ left, all }) => [left, all]), [[2, 2], [3, 3], [2, 4], [2, 4]])
  assert.deepEqual([periods[2].done, periods[2].dropped, periods[2].opened], [1, 1, 1])
})

test('what is opened again is left again', () => {
  const { periods } = course([task(at(1), [at(1, 13), 'completed'], [at(2), 'open'])], 'day', at(3))
  assert.deepEqual(periods.map((period) => period.left), [0, 1, 1])
})

test('times lost in an import are unknown, not one great day', () => {
  const many = Array.from({ length: AT_ONCE + 1 }, () => task(at(1)))
  const { periods, unknown, counted } = course([...many, task(at(2)), task(null), { ...task(at(2, 14)), state: 'completed' }], 'day', at(2, 20))
  assert.deepEqual([unknown, counted, periods.length], [AT_ONCE + 3, 1, 1])
})

test('an epic is no work, and a week begins on Monday', () => {
  assert.equal(course([{ ...task(at(1)), kind: 'epic' }], 'week', at(9)).counted, 0)
  assert.equal(new Date(startOf(at(4), 'week')).getDay(), 1)
})
