import assert from 'node:assert/strict'
import { test } from 'node:test'
import { longest, reach, toEpics } from './chain.ts'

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

test('only the visible ends lead to their epics, sharing the rest of the way to the root', () => {
  const epic = (id: string, place: string | null) => ({ id, kind: 'epic', place, needs: [] as string[] })
  const task = (id: string, place: string, ...needs: string[]) => ({ id, kind: 'task', place, needs })
  const root = epic('root', null), pier = epic('pier', root.id), boats = epic('boats', root.id)
  const a = task('a', boats.id), b = task('b', pier.id, 'a'), c = task('c', pier.id, 'a'), alone = task('alone', boats.id)
  const all = [root, pier, boats, a, b, c, alone]
  const byId = new Map(all.map((item) => [item.id, item]))
  assert.deepEqual(toEpics([a, b, c], byId), {
    epics: [pier, root],
    links: [{ from: 'b', to: 'pier' }, { from: 'pier', to: 'root' }, { from: 'c', to: 'pier' }],
  })
  assert.deepEqual(toEpics([a], byId).epics, [boats, root], 'a hidden follower does not continue a chain')
  const { epics, links } = toEpics(all, byId)
  assert.deepEqual(epics, [])
  assert.ok(links.some(({ from, to }) => from === alone.id && to === boats.id))
  for (const item of all) {
    const path = reach(item.id, (id) => [...all.filter((other) => other.needs.includes(id)).map((other) => other.id), ...links.filter((line) => line.from === id).map((line) => line.to)])
    assert.ok(path.has('root'), item.id)
  }
  assert.deepEqual(longest(all), ['a', 'b'])
})
