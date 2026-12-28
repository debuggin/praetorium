import assert from 'node:assert/strict'
import { test } from 'node:test'
import { coloured, marked } from './code.ts'

test('a line keeps every sign it has', () => {
  for (const line of ['pub fn price(adults: u32) -> u32 { // cents', 'x = "a \\" b" # note', "let s = 'a", ''])
    assert.equal(coloured(line).map((bit) => bit.text).join(''), line)
  assert.deepEqual(coloured('return sell(3)').filter((bit) => bit.as).map((bit) => bit.as), ['word', 'digits'])
})

test('hits are marked, and a pattern of another engine is no fault', () => {
  assert.deepEqual(marked('price of Price', 'price', true), [[0, 5], [9, 14]])
  assert.deepEqual(marked('a', '(?P<x>a)(', false), [])
})
