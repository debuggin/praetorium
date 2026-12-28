import assert from 'node:assert/strict'
import { test } from 'node:test'
import { fromEpics, longest, reach } from './chain.ts'
import { lay } from './layout.ts'

const items = [
  { id: 'a', needs: [] }, { id: 'b', needs: ['a'] }, { id: 'c', needs: ['b', 'a'] }, { id: 'd', needs: ['a', 'gone'] }, { id: 'e', needs: ['c'] },
]

test('the longest chain is found, the first to be done first', () => {
  assert.deepEqual(longest(items), ['a', 'b', 'c', 'e'])
  assert.deepEqual(longest([]), [])
})

test('all that something waits for is reached', () => {
  const needs = new Map(items.map((item) => [item.id, item.needs]))
  assert.deepEqual([...reach('c', (id) => needs.get(id) ?? [])].sort(), ['a', 'b', 'c'])
})

test('an epic leads to the visible starts, even when the rest of a chain belongs elsewhere', () => {
  const epic = (id: string, place: string | null) => ({ id, kind: 'epic', place, needs: [] as string[] })
  const task = (id: string, place: string, ...needs: string[]) => ({ id, kind: 'task', place, needs })
  const root = epic('root', null), pier = epic('pier', root.id), boats = epic('boats', root.id)
  const a = task('a', boats.id), b = task('b', pier.id, 'a'), c = task('c', pier.id, 'a'), alone = task('alone', boats.id)
  const all = [root, pier, boats, a, b, c, alone]
  const byId = new Map(all.map((item) => [item.id, item]))
  assert.deepEqual(fromEpics([a, b, c], byId), {
    epics: [boats, root, pier],
    links: [{ from: 'boats', to: 'a' }, { from: 'root', to: 'boats' }, { from: 'root', to: 'pier' }],
  })
  assert.ok(fromEpics([b], byId).links.some(({ from, to }) => from === pier.id && to === b.id), 'a hidden prerequisite does not count')
  const { epics, links } = fromEpics(all, byId)
  assert.deepEqual(epics, [])
  assert.ok(links.some(({ from, to }) => from === boats.id && to === alone.id))
  assert.deepEqual(longest(all), ['a', 'b'])
})

test('every link runs right from the root, down on a phone, and every item can be traced back to it', () => {
  const shown = [
    { id: 'last', kind: 'task', place: 'pier', needs: ['first', 'next'] },
    { id: 'first', kind: 'task', place: 'boats', needs: [] },
    { id: 'next', kind: 'task', place: 'pier', needs: ['first'] },
  ]
  const all = [...shown, ...['pier', 'boats', 'root'].map((id) => ({ id, kind: 'epic', place: id === 'root' ? null : 'root', needs: [] }))]
  const { epics, links } = fromEpics(shown, new Map(all.map((item) => [item.id, item])))
  const edges = [...links, ...shown.flatMap(({ id, needs }) => needs.map((from) => ({ from, to: id })))]
  const nodes = [...shown, ...epics].map(({ id }) => ({ id, w: 220, h: 62 }))
  const at = new Map(nodes.map(({ id }, n) => [id, n]))
  for (const across of [undefined, 2]) {
    const { x, y } = lay({ kind: 'order', nodes, edges, across })
    const start = (id: string) => (across ? y : x)[at.get(id)!]
    assert.equal(start('root'), 0)
    for (const { from, to } of edges) assert.ok(start(from) + (across ? 62 : 220) < start(to), `${from} before ${to}`)
  }
  assert.equal(nodes.length, all.length)
  const reached = reach('root', (id) => edges.filter(({ from }) => from === id).map(({ to }) => to))
  for (const { id } of all) assert.ok(reached.has(id), id)
})
