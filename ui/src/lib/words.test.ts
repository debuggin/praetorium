import assert from 'node:assert/strict'
import { test } from 'node:test'
import { modelOf, nameOf } from './words.ts'

test('an account is called as its app says, and two of one name by their folders as well', () => {
  const home = (app: string, account: string, called: string | null) => ({ app, account, homes: [account], called })
  const homes = [home('claude', 'claude', 'mate@harbour.example'), home('claude', 'claude-night', 'mate@harbour.example'), home('codex', 'codex', 'mate@harbour.example'), { ...home('antigravity', 'antigravity', null), homes: ['antigravity', 'antigravity-cli'] }]
  assert.equal(nameOf(homes, 'codex', 'codex'), 'mate@harbour.example')
  assert.equal(nameOf(homes, 'claude', 'claude-night'), 'mate@harbour.example, claude-night')
  assert.equal(nameOf(homes, 'antigravity', 'antigravity'), 'antigravity')
  assert.equal(nameOf(homes, 'antigravity', 'antigravity-cli'), 'antigravity', 'two folders of one account')
  assert.equal(nameOf(homes, 'claude', '?'), 'account unknown')
})
test('an agent that no model has answered is not one of an unknown model', () => {
  const says = (model: string | null, calls: number, state: string) => modelOf({ model, calls, state })
  assert.equal(says('gpt-6.3-astra', 0, 'ended'), 'gpt-6.3-astra')
  assert.equal(says(null, 0, 'running'), 'no answer yet')
  assert.equal(says(null, 0, 'ended'), 'no answer')
  assert.equal(says(null, 3, 'ended'), 'model unknown')
})
