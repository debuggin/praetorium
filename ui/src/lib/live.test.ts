import assert from 'node:assert/strict'
import { test } from 'node:test'
import { Live, named, valuesOf } from './live.ts'

const later = () => new Promise((done) => setTimeout(done))
/** A program that answers when it is told to. */
function program() {
  const asks: { query: string; answer: (told: object) => Promise<unknown> }[] = []
  const left: number[] = []
  const live = new Live(
    ({ query }) => new Promise((done) => asks.push({ query, answer: (told) => (done(told as never), later()) })),
    (n) => left.push(n),
  )
  const heard: string[] = []
  const listener = (name: string) => ({ show: ({ json }: { json?: unknown }) => void heard.push(`${name} ${json}`), wrong: (message: string) => void heard.push(`${name} wrong ${message}`) })
  return { live, asks, left, heard, listener }
}

test('two places that show the same ask once, and the second has what the first has', async () => {
  const { live, asks, left, heard, listener } = program()
  const one = live.watch('tide', 'now', { b: 1, a: 'x' }, 0, listener('one'))
  assert.equal(asks.length, 0, 'nothing is asked before the news is heard')
  live.begin()
  const two = live.watch('tide', 'now', { a: 'x', b: 1, c: undefined }, 0, listener('two'))
  await asks[0].answer({ n: 7, answer: { at: 1, json: 3 } })
  const three = live.watch('tide', 'now', { a: 'x', b: 1 }, 0, listener('three'))
  await later()
  assert.deepEqual([asks.length, heard], [1, ['one 3', 'two 3', 'three 3']])
  live.hears(8)
  assert.equal(asks.length, 1)
  live.hears(7)
  await asks[1].answer({ n: 7, wrong: 'away' })
  assert.deepEqual(heard.slice(3), ['one wrong away', 'two wrong away', 'three wrong away'])
  one(), two()
  assert.deepEqual(left, [])
  three(), three()
  assert.deepEqual(left, [7])
})

test('an answer that is overtaken or comes too late is let go', async () => {
  const { live, asks, left, heard, listener } = program()
  live.begin()
  const stop = live.watch('tide', 'now', {}, 0, listener('one'))
  // The news was gone for a moment, so all is asked again.
  live.end(), live.begin()
  await asks[1].answer({ n: 2, answer: { at: 2, json: 'new' } })
  await asks[0].answer({ n: 1, answer: { at: 1, json: 'old' } })
  assert.deepEqual(heard, ['one new'])
  stop()
  const other = live.watch('tide', 'then', {}, 0, listener('two'))
  other()
  await asks[2].answer({ n: 3, answer: { at: 3, json: 'late' } })
  assert.deepEqual([heard, left], [['one new'], [2, 3]])
  // One that has none yet says nothing until the news tells.
  live.watch('tide', 'slow', {}, 0, listener('three'))
  await asks[3].answer({ n: 4 })
  assert.equal(heard.length, 1)
  live.hears(4)
  await asks[4].answer({ n: 4, answer: { at: 4, json: 'at last' } })
  assert.deepEqual(heard, ['one new', 'three at last'])
})

test('news can overtake the number, also when the page starts listening again', async () => {
  const { live, asks, heard, listener, left } = program()
  live.begin()
  const stop = live.watch('tide', 'level', {}, 0, listener('water'))
  live.watch('tide', 'speed', {}, 0, listener('wind'))
  live.hears(7)
  live.hears(7)
  assert.equal(asks.length, 2, 'neither number is known')
  await asks[1].answer({ n: 8 })
  assert.equal(asks.length, 2, 'the news was for somebody else')
  await asks[0].answer({ n: 7 })
  assert.deepEqual(asks.map(({ query }) => query), ['level', 'speed', 'level'])
  await asks[2].answer({ n: 7, answer: { at: 1, json: 3 } })
  assert.deepEqual(heard, ['water 3'])

  live.end()
  live.begin()
  live.hears(9)
  live.hears(10)
  stop()
  await asks[3].answer({ n: 9 })
  await asks[4].answer({ n: 10, answer: { at: 2, json: 'old' } })
  assert.deepEqual(left, [7, 9])
  assert.deepEqual(asks.slice(5).map(({ query }) => query), ['speed'])
  await asks[5].answer({ n: 10, answer: { at: 3, json: 'new' } })
  assert.deepEqual(heard, ['water 3', 'wind new'])
})

test('rows are objects by the names of their columns', () => {
  const columns = [{ name: 'at', type: 'Int64' }, { name: 'body', type: 'String' }]
  assert.deepEqual(named({ at: 1, columns, rows: [[1, 'a'], [2, null]] }).rows, [{ at: 1, body: 'a' }, { at: 2, body: null }])
  assert.deepEqual(named({ at: 1, json: [1] }), { at: 1, json: [1] })
  assert.equal(valuesOf({ b: 1, a: null, c: undefined }), '{"a":null,"b":1}')
})
