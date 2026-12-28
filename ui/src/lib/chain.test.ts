import assert from 'node:assert/strict'
import { test } from 'node:test'
import { epicLinks, longest, reach } from './chain.ts'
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
  const epic = (id: string, place: string | null) => ({ id, project: 'harbour', kind: 'epic', place, needs: [] as string[] })
  const task = (id: string, place: string, ...needs: string[]) => ({ id, project: 'harbour', kind: 'task', place, needs })
  const root = epic('root', null), pier = epic('pier', root.id), boats = epic('boats', root.id)
  const a = task('a', boats.id), b = task('b', pier.id, 'a'), c = task('c', pier.id, 'a'), alone = task('alone', boats.id)
  const all = [root, pier, boats, a, b, c, alone]
  const byId = new Map(all.map((item) => [item.id, item]))
  assert.deepEqual(epicLinks([a, b, c], byId), {
    epics: [boats, root, pier],
    links: [{ from: 'boats', to: 'a' }, { from: 'root', to: 'boats' }, { from: 'root', to: 'pier' }],
  })
  assert.ok(epicLinks([b], byId).links.some(({ from, to }) => from === pier.id && to === b.id), 'a hidden prerequisite does not count')
  assert.deepEqual(epicLinks([a, b, c], byId, true), {
    epics: [pier, root],
    links: [{ from: 'b', to: 'pier' }, { from: 'pier', to: 'root' }, { from: 'c', to: 'pier' }],
  })
  const { epics, links } = epicLinks(all, byId)
  assert.deepEqual(epics, [])
  assert.ok(links.some(({ from, to }) => from === boats.id && to === alone.id))
  assert.deepEqual(longest(all), ['a', 'b'])
})

test('a prerequisite outside the project does not leave the first work of this project in a loose group', () => {
  const root = { id: 'root', project: 'harbour', kind: 'epic', place: null, needs: [] }
  const other = { ...root, id: 'other', project: 'town' }
  const street = { ...other, kind: 'task', id: 'street', place: other.id }
  const gate = { ...root, kind: 'task', id: 'gate', place: root.id, needs: [street.id] }
  const all = [root, other, street, gate]
  const { links } = epicLinks([gate, street], new Map(all.map((item) => [item.id, item])))
  assert.deepEqual(links, [{ from: root.id, to: gate.id }, { from: other.id, to: street.id }])
})

test('every link runs right, down on a phone, and every item connects to the root at either end', () => {
  const shown = [
    { id: 'last', kind: 'task', place: 'pier', needs: ['first', 'next'] },
    { id: 'first', kind: 'task', place: 'boats', needs: [] },
    { id: 'next', kind: 'task', place: 'pier', needs: ['first'] },
  ].map((item) => ({ ...item, project: 'harbour' }))
  const all = [...shown, ...['pier', 'boats', 'root'].map((id) => ({ id, project: 'harbour', kind: 'epic', place: id === 'root' ? null : 'root', needs: [] }))]
  const byId = new Map(all.map((item) => [item.id, item]))
  for (const rootLast of [false, true]) {
    const { epics, links } = epicLinks(shown, byId, rootLast)
    const edges = [...shown.flatMap(({ id, needs }) => needs.map((from) => ({ from, to: id }))), ...links]
    const nodes = [...shown, ...epics].map(({ id }) => ({ id, w: 220, h: 62 }))
    const at = new Map(nodes.map(({ id }, n) => [id, n]))
    for (const across of [undefined, 2]) {
      const { x, y } = lay({ kind: 'order', nodes, edges, across, rootLast })
      const along = across ? y : x
      const start = (id: string) => along[at.get(id)!]
      assert.equal(start('root'), rootLast ? Math.max(...along) : 0)
      for (const { from, to } of edges) assert.ok(start(from) + (across ? 62 : 220) < start(to), `${from} before ${to}`)
    }
    assert.equal(nodes.length, at.size)
    const reached = reach('root', (id) => edges.filter((line) => (rootLast ? line.to : line.from) === id).map((line) => rootLast ? line.from : line.to))
    assert.equal(reached.size, nodes.length)
  }
})
