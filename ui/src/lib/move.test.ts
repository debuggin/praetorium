import assert from 'node:assert/strict'
import { test } from 'node:test'
import { origins, sideOf, type Box } from './move.ts'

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

test('a card comes from the edges it is nearest to', () => {
  const room = { w: 1200, h: 600 }
  const side = (x: number, y: number, w: number, h: number) => sideOf({ x, y, w, h }, room)
  for (const [box, is, says] of [
    [[0, 0, 300, 300], [-1, -1], 'a corner'], [[900, 300, 300, 300], [1, 1], 'the corner across from it'],
    [[300, 0, 300, 300], [0, -1], 'the middle of the upper row'], [[600, 300, 300, 300], [0, 1], 'the middle of the lower row'],
    [[0, 0, 300, 600], [-1, 0], 'a column at the left'], [[900, 0, 300, 600], [1, 0], 'a column at the right'],
    [[0, 0, 1200, 200], [0, -1], 'the upper row'], [[0, 200, 300, 200], [-1, 0], 'the middle of the left side'],
    [[300, 0, 300, 600], [0, 1], 'a column in the middle, as near to above as to below'],
    [[0, 200, 1200, 200], [1, 0], 'a row in the middle, as near to the left as to the right'], [[0, 0, 1200, 600], [1, 0], 'all there is'],
    [[0, 1, 300, 299], [-1, -1], 'a corner, one point off'],
  ] as [[number, number, number, number], [number, number], string][]) assert.deepEqual(side(...box), is, says)
})
