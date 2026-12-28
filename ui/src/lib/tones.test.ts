import assert from 'node:assert/strict'
import { test } from 'node:test'
import { rowsOf, toned } from './tones.ts'

const one = (id: string, parent: string | null = 'main', updated = 0) => ({ id, parent, sub: !!parent, updated })
const crew = (from: number, to: number) => Array.from({ length: to - from }, (_, n) => one(`mate ${from + n}`, 'main', from + n))

test('the main agent has ember, and thirteen others have a tone of their own', () => {
  const tones = toned(new Map(), [one('lone', null), one('main', null), ...crew(0, 12)])
  assert.equal(tones.get('main'), 'tone-3')
  assert.equal(new Set(tones.values()).size, 14)
})
test('an agent keeps its tone while others come and go and the order changes', () => {
  const first = toned(new Map(), [one('main', null), ...crew(0, 8)])
  const later = [one('main', null), ...crew(4, 12).map((mate, n) => ({ ...mate, updated: 100 - n }))]
  const second = toned(first, later)
  for (const { id } of later) if (first.has(id)) assert.equal(second.get(id), first.get(id), id)
  assert.equal(new Set(later.map(({ id }) => second.get(id))).size, 9, 'the new ones take what nobody has')
  assert.deepEqual(toned(second, []), second, 'when officina begins again it knows them still')
})
test('with more agents than tones no two beside each other have the same', () => {
  let tones = toned(new Map(), [one('main', null), ...crew(0, 30)])
  tones = toned(tones, [one('main', null), ...crew(0, 60)])
  const rows = rowsOf([one('main', null), ...crew(0, 60)]).map(({ agent }) => tones.get(agent.id))
  rows.forEach((tone, n) => n && assert.notEqual(tone, rows[n - 1], `${n}`))
})
