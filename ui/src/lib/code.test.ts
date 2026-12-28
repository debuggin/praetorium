import assert from 'node:assert/strict'
import { test } from 'node:test'
import { coloured, counted, isCut, marked, type Part, sitesOf } from './code.ts'

test('a line keeps every sign it has', () => {
  for (const line of ['pub fn price(adults: u32) -> u32 { // cents', 'x = "a \\" b" # note', "let s = 'a", ''])
    assert.equal(coloured(line).map((bit) => bit.text).join(''), line)
  assert.deepEqual(coloured('return sell(3)').filter((bit) => bit.as).map((bit) => bit.as), ['word', 'digits'])
})

test('hits are marked, and a pattern of another engine is no fault', () => {
  assert.deepEqual(marked('price of Price', 'price', true), [[0, 5], [9, 14]])
  assert.deepEqual(marked('a', '(?P<x>a)(', false), [])
})

test('what forma says so far counts, and what it does not say is no zero', () => {
  const sites = [{ path: 'src/refunds.rs', from: 3, to: 9, name: 'give_back', at: '4', how: null }]
  const part = (...told: Part['told']): Part => ({ name: 'price', from: 1, to: 2, lines: [], told })
  const behind = part({ says: 'not read yet: 1 source; what stands here can change with src/refunds.rs', sites: [], more: [] }, { says: 'without that, called by 1', sites, more: [] }, { says: 'calls 1', sites: [], more: [] })
  assert.deepEqual([counted(behind), sitesOf(behind, 'called by ')], [['called by 1 so far', 'calls 1'], sites])
  const short = part({ says: "called by nothing the compiler sees", sites: [], more: ["searches: sed -n '1,2p' -- 'D:/harbour/a.rs'"] })
  assert.deepEqual([counted(short), isCut(short), isCut(behind), counted(part())], [['called by nothing the compiler sees'], true, false, []])
})
