import assert from 'node:assert/strict'
import { test } from 'node:test'
import { brief, briefly, bytes, daysOf, large, lastDays, linesOf, parts, percent, span, stands, sums, tens, three, total, until } from './usage.ts'

test('large numbers are said in three figures', () => {
  assert.deepEqual([0, 7, 999, 1500, 45_670, 999_600, 1_152_000_000].map(brief), ['0', '7', '999', '1.50 k', '45.7 k', '1.00 M', '1.15 bn'])
  assert.deepEqual([3 * 2 ** 30, 200 * 2 ** 20].map(bytes), ['3.0 GB', '200 MB'])
  assert.deepEqual([0, 0.01, 0.4, 0.97, 54.4].map(percent), ['0%', '<0.1%', '0.4%', '1%', '54%'])
})
test('the large number is the sum of the three parts below it', () => {
  const sum = { fresh: 3, cached: 1000, written: 200, output: 50, answers: 1 }
  assert.equal(total(sum), 1253)
  assert.deepEqual(three(sum), { output: 50, uncached: 203, cached: 1000 })
})
test('the parts as they are shown add up to the sum as it is shown', () => {
  const back = (text: string) => parseFloat(text) * ({ k: 1e3, M: 1e6, bn: 1e9 }[text.split(' ')[1]] ?? 1)
  let seed = 7
  const chance = () => (seed = (seed * 16807) % 2147483647) / 2147483647
  for (let n = 0; n < 5000; n++) {
    const parts = { output: Math.round(10 ** (chance() * 9)), uncached: Math.round(10 ** (chance() * 10)), cached: Math.round(10 ** (chance() * 11)) }
    const shown = briefly(parts)
    const sum = Object.values(shown).reduce((all, text) => all + back(text), 0)
    // Rounded to the figures of the sum, a half may go either way.
    const whole = back(brief(parts.output + parts.uncached + parts.cached))
    assert.ok(Math.abs(sum - whole) <= whole * 0.00500001, `${JSON.stringify(shown)} beside ${whole}`)
    const { value, digits } = large(whole)
    assert.ok(Math.abs(sum - whole) <= (whole / value) * 10 ** -digits * 0.500001, `${JSON.stringify(shown)} beside ${whole}`)
  }
})
test('a number of days is put right to the nearest that there is', () => {
  assert.deepEqual(['12', ' 3.6 ', '0', '-4', '900', 'some', ''].map((text) => daysOf(text, 57, 7)), [12, 4, 1, 1, 57, 7, 7])
})
test('a part of a bar ends at the sum of all up to it', () => {
  assert.deepEqual(sums([50, 203, 1000]), [50, 253, 1253])
})
test('a scale begins a power of ten under the smallest number', () => {
  assert.deepEqual(tens([0, 25_000, 3_000_000]), [10_000, 100_000, 1_000_000])
  assert.deepEqual(tens([1000]), [100, 1000])
  assert.deepEqual(tens([0, 0]), [])
})
test('a limit says how long it counts and how much of its time is over', () => {
  const week = { name: 'codex', minutes: 10080, used: 42, plan: null, at: 0, about: null }
  assert.deepEqual([span(week), span({ ...week, minutes: 300 }), span({ name: 'spend_limit', minutes: 0 })], ['7 days', '5 hours', 'spend limit'])
  const now = 1_800_000_000_000
  assert.deepEqual(stands({ ...week, until: now + 3.5 * 86_400_000 }, now), { passed: 50, over: false })
  assert.deepEqual(stands({ ...week, until: now - 1 }, now), { passed: null, over: true })
  assert.deepEqual(stands({ ...week, until: null }, now), { passed: null, over: false })
  assert.deepEqual([until(90 * 60_000), until(50 * 3_600_000), until(86_400_000)], ['1 h 30 min', '2 days 2 h', '1 day'])
})
test('each disk has a line of its own, with a gap while it was away', () => {
  const point = (at: number, disks: Record<string, number>) => ({ at, cpu: null, memory: null, disks, gpu: null, agents: [0, 0] as [number, number] })
  const lines = linesOf([point(1, { 'D:': 0, 'C:': 5 }), point(2, { 'D:': 0 }), point(3, { 'D:': 0, 'C:': 7 })], ['E:'])
  assert.equal(new Set(lines.map((line) => line.colour)).size, 3)
  assert.deepEqual(lines.map((line) => line.name), ['C:', 'D:', 'E:'])
  assert.deepEqual(lines.map((line) => parts(line.points).map((part) => part.map(({ value }) => value))), [[[5], [7]], [[0, 0, 0]], []])
})
test('days begin at midnight, also when the clock is changed', () => {
  const days = lastDays(new Date(2026, 2, 31, 15).getTime(), 5)
  assert.equal(days.length, 5)
  assert.ok(days.every((day) => new Date(day).getHours() === 0))
  assert.equal(new Date(days[4]).getDate(), 31)
})
