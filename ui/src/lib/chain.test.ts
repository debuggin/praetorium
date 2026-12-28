import assert from 'node:assert/strict'
import { test } from 'node:test'
import { longest, reach } from './chain.ts'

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
