import assert from 'node:assert/strict'
import { test } from 'node:test'
import { question, replies, waiting } from './board.ts'
import type { Agent, Item } from './data.svelte.ts'

const agent = (id: string, at: number) => ({
  id, state: 'running', turn: 'open', doing: [{ questions: ['Which crossing?'], at }],
} as Agent)
const item = (id: string, waits: string[] = []) => ({ id, waits } as Item)

test('only personal conversations still open for an answer stand below questions, in turn order', () => {
  const one = { ...agent('First', 10), state: 'idle', turn: 'done', last_line: 'Ready?', turned: 1, updated: 9 } as Agent
  const two = { ...one, id: 'Second', turned: 2, updated: 3 }
  const busy = { ...two, state: 'running' } as Agent
  assert.deepEqual(replies([busy]), [busy])
  assert.equal(question(busy), undefined)
  assert.deepEqual(replies([one, two, { ...one, sub: true }, { ...one, parent: 'Second' }, { ...one, scripted: true },
    { ...one, state: 'ended' }, { ...one, state: 'unknown' }, { ...one, turn: 'open' }, { ...one, last_line: null }]), [two, one])
})

test('an old question, a question mark or silence alone never calls for the user', () => {
  const one = agent('Fares', 10)
  for (const state of ['idle', 'ended', 'unknown'] as const) assert.equal(question({ ...one, state }), undefined)
  assert.equal(question({ ...one, turn: 'done', last_line: 'Where to?' }), undefined)
  assert.equal(question({ ...one, doing: [], latest: 'What would ten pay?' }), undefined)
})

test('the question holding up most comes first, with direct waits counted once and resolved ones left out', () => {
  const sale = item('Sell a ticket', ['Fares', 'Discount'])
  const kiosk = item('Open the kiosk', ['Fares'])
  const pier = item('Paint the pier')
  const held = new Map([['Office', [item('Fares'), item('Discount')]], ['Keeper', [item('Signs')]]])
  const after = new Map([['Fares', [sale, kiosk]], ['Discount', [sale]], ['Signs', [pier]]])
  const all = waiting([agent('Keeper', 1), agent('Office', 3), agent('Roof', 2)], held, after)
  assert.deepEqual(all.map(({ agent, blocked }) => [agent.id, blocked]), [['Office', [sale, kiosk]], ['Keeper', []], ['Roof', []]])
})
