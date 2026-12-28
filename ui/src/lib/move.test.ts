import assert from 'node:assert/strict'
import { test } from 'node:test'
import { origins, type Box } from './move.ts'

const at = (y: number): Box => ({ x: 0, y, w: 100, h: 30 })
/** What moves between two pictures of a list, each row with its place. */
const moves = (before: [string, string, number][], now: [string, string, number][]) => {
  const was = origins(new Map(before.map(([row, name, y]) => [row, { name, box: at(y) }])), new Map(now.map(([row, name]) => [row, name])))
  return now.flatMap(([row, , y]) => (was.has(row) && was.get(row)!.y !== y ? [[row, was.get(row)!.y, y]] : []))
}

test('two rows of one thing each keep their own place when nothing changes', () => {
  const list: [string, string, number][] = [['first', 'memory:t-x2k9d', 0], ['other', 'memory:t-sh0rt', 30], ['second', 'memory:t-x2k9d', 60]]
  assert.deepEqual(moves(list, list), [])
  assert.deepEqual(moves(list, [['other', 'memory:t-sh0rt', 0], ['first', 'memory:t-x2k9d', 30], ['second', 'memory:t-x2k9d', 60]]), [['other', 30, 0], ['first', 0, 30]])
})

test('a thing that goes to another list comes from where it stood, unless that cannot be told', () => {
  assert.deepEqual(moves([['here', 'task:p-aaaaa', 0]], [['there', 'task:p-aaaaa', 90]]), [['there', 0, 90]])
  assert.deepEqual(moves([['one', 'task:p-aaaaa', 0], ['two', 'task:p-aaaaa', 30]], [['there', 'task:p-aaaaa', 90]]), [])
  assert.deepEqual(moves([['one', 'task:p-aaaaa', 0]], [['one', 'task:p-aaaaa', 0], ['more', 'task:p-aaaaa', 30]]), [], 'a second one that comes does not travel out of the first')
})
