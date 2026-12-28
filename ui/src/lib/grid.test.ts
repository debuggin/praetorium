import assert from 'node:assert/strict'
import { test } from 'node:test'
import { add, fits, place, preset, shape, shift } from './grid.ts'
import type { Card } from './boards.svelte.ts'

function check(cards: Card[]) {
  for (const c of cards) {
    assert.ok(c.x >= 0 && c.y >= 0 && c.w > 0 && c.h > 0 && c.x + c.w <= 12 && c.y + c.h <= 12)
    assert.ok(fits(c, cards.filter((other) => other !== c)))
  }
}

for (const [w, h] of [[2560,720], [1080,1920], [1366,768], [390,844]]) {
  test(`the ${w} by ${h} preset, displaced neighbours and a full board`, () => {
    const size = shape(w, h)
    const cards = preset(size)
    check(cards)
    assert.equal(cards.reduce((a, c) => a + c.w * c.h, 0), 144)
    for (const c of cards) for (const resize of [true, false]) for (const n of [-12, -1, 1, 12]) {
      const next = place(cards, shift(c, n, n, resize, size), size)
      if (next) {
        check(next)
        assert.equal(next.length, cards.length)
      }
    }
    let more = add(cards, 'task:p-abcde', size)
    assert.ok(more)
    for (let n = 0; more && n <= 144; n++) {
      check(more)
      more = add(more, 'task:' + n, size)
    }
    assert.equal(more, null)
    assert.deepEqual(cards, preset(size))
  })
}
