import assert from 'node:assert/strict'
import { test } from 'node:test'
import { add, columns, fits, land, onward, preset, same, shape, unitOf, type Held, type Shape, type Unit } from './grid.ts'
import type { Card } from './boards.svelte.ts'

function check(cards: Card[]) {
  for (const c of cards) {
    assert.ok(c.x >= 0 && c.y >= 0 && c.w > 0 && c.h > 0 && c.x + c.w <= 12 && c.y + c.h <= 12)
    assert.ok(fits(c, cards.filter((other) => other !== c)))
  }
}
/** The boards of the Xeneon Edge, a notebook, an upright ZenScreen and a phone. */
const units: Record<Shape, Unit> = { wide: unitOf(2532, 654), across: unitOf(1338, 702), tall: unitOf(1052, 1854), narrow: unitOf(374, 1250) }
/** Taken at its middle and carried so many twelfths. */
const carried = (cards: Card[], source: string, by: [number, number], corner = false, unit: Unit = units.wide): Held => {
  const c = cards.find((one) => one.source === source)!
  return { source, corner, by, at: [c.x + c.w / 2 + by[0], c.y + c.h / 2 + by[1]], unit }
}
const at = (cards: Card[], source: string) => {
  const { x, y, w, h } = cards.find((c) => c.source === source)!
  return [x, y, w, h]
}
const by = (cards: Card[], source: string, move: [number, number], size: Shape, corner = false) => land(cards, carried(cards, source, move, corner, units[size]))

for (const [w, h] of [[2560, 720], [1080, 1920], [1366, 768], [390, 844]])
  test(`${w} by ${h}: wherever a card or its corner is carried, all cards stay on the board, apart, and none is lost`, () => {
    const size = shape(w, h)
    const cards = preset(size)
    check(cards)
    assert.equal(cards.reduce((a, c) => a + c.w * c.h, 0), 144)
    for (const c of cards) for (const corner of [true, false]) {
      for (let x = -12; x <= 12; x += 1.5) for (let y = -12; y <= 12; y += 1.5) {
        const next = by(cards, c.source, [x, y], size, corner)
        check(next)
        assert.deepEqual(next.map((one) => one.source), cards.map((one) => one.source))
      }
      assert.ok(same(by(cards, c.source, [0, 0], size, corner), cards), 'where it was taken up everything is as it was')
    }
    let more = add(cards, 'task:p-abcde', size, units[size])
    // On a phone two halves of a row would be too narrow to read, and all rows are taken: there Auto finds the room.
    assert.equal(!!more, size !== 'narrow')
    for (let n = 0; more && n <= 144; n++) {
      check(more)
      more = add(more, 'task:' + n, size, units[size])
    }
    assert.equal(more, null)
    assert.deepEqual(cards, preset(size))
  })

test('in its own row or column a card goes past the others, which move back by its room and keep their size', () => {
  const tall = preset('tall')
  const below = by(tall, 'waiting', [0, 4.5], 'tall')
  assert.deepEqual(['crew', 'queue', 'waiting', 'day', 'load'].map((s) => at(below, s)), [[0, 0, 6, 5], [6, 0, 6, 5], [0, 5, 12, 2], [0, 7, 12, 2], [0, 9, 6, 3]])
  assert.deepEqual(by(below, 'waiting', [0, -4.5], 'tall'), tall, 'and the same way back')
  const first = by(preset('wide'), 'queue', [-6, 0], 'wide')
  assert.deepEqual(['queue', 'waiting', 'day', 'crew', 'load'].map((s) => at(first, s)), [[0, 0, 3, 12], [3, 0, 3, 5], [3, 5, 3, 7], [6, 0, 3, 12], [9, 0, 3, 7]])
})

test('on a card it cannot go past, the two change places and nothing else moves', () => {
  const wide = preset('wide')
  const next = by(wide, 'waiting', [3, 0], 'wide')
  assert.deepEqual(['waiting', 'crew'].map((s) => at(next, s)), [[3, 0, 3, 12], [0, 0, 3, 5]])
  for (const s of ['queue', 'day', 'load']) assert.deepEqual(at(next, s), at(wide, s))
})

test('in the empty it lies where it is let go, and in a gap that is too small as large as the gap', () => {
  const cards: Card[] = [{ source: 'a', x: 0, y: 0, w: 3, h: 6 }, { source: 'b', x: 9, y: 0, w: 3, h: 12 }]
  assert.deepEqual(at(by(cards, 'a', [4.4, 2.6], 'wide'), 'a'), [4, 3, 3, 6])
  assert.deepEqual(at(by(cards, 'a', [4.4, 2.6], 'wide'), 'b'), [9, 0, 3, 12])
  const gap: Card[] = [{ source: 'a', x: 0, y: 0, w: 3, h: 12 }, { source: 'b', x: 3, y: 0, w: 9, h: 7 }]
  assert.deepEqual(at(by(gap, 'a', [4, 3], 'wide'), 'a'), [4, 7, 3, 5])
})

test('what the corner meets moves on into the empty, gets smaller at an end, and stops it at the least size', () => {
  const cards: Card[] = [{ source: 'a', x: 0, y: 0, w: 3, h: 12 }, { source: 'b', x: 3, y: 0, w: 3, h: 12 }]
  const wider = (n: number) => by(cards, 'a', [n, 0], 'wide', true)
  assert.deepEqual([at(wider(4), 'a'), at(wider(4), 'b')], [[0, 0, 7, 12], [7, 0, 3, 12]])
  assert.deepEqual([at(wider(7), 'a'), at(wider(7), 'b')], [[0, 0, 10, 12], [10, 0, 2, 12]])
  assert.ok(same(wider(9), wider(7)), 'the corner may be carried on, but not more is taken')
  assert.deepEqual(at(by(cards, 'a', [-9, -11], 'wide', true), 'a'), [0, 0, 2, 4])
})

test('a step by key goes on to the next place that is another, and the step back undoes it', () => {
  for (const size of ['wide', 'across', 'tall', 'narrow'] as const) {
    const cards = preset(size)
    for (const c of cards) for (const corner of [true, false]) for (const [dx, dy] of [[1, 0], [0, 1], [-1, 0], [0, -1]] as const) {
      const step = onward(cards, carried(cards, c.source, [0, 0], corner, units[size]), [dx, dy])
      if (!step) continue
      assert.ok(!same(step.cards, cards))
      check(step.cards)
      assert.ok(same(onward(cards, step.held, [-dx, -dy])!.cards, cards), `${size} ${c.source} ${dx} ${dy}`)
    }
  }
})

test('what a card needs at least is counted in points: on the Xeneon Edge five stand side by side, on a phone none', () => {
  const beside = (size: Shape) => {
    let cards: Card[] = [{ source: '0', x: 0, y: 0, w: 12, h: 12 }]
    for (let n = 0; n < 6; n++) {
      // Each is made as narrow as it goes, and the next one takes the empty room beside it.
      cards = by(cards, String(n), [-12, 0], size, true)
      const { x, w } = cards[n]
      if (x + w > 9) break
      cards = [...cards, { source: String(n + 1), x: x + w, y: 0, w: 12 - x - w, h: 12 }]
    }
    return cards.filter((c) => c.w * units[size][0] - 12 >= 250).length
  }
  assert.ok(beside('wide') >= 5)
  assert.equal(beside('narrow'), 1)
})

test('the last column and the one before it are told by where cards begin', () => {
  const of = (...all: [number, number][]) => columns(all.map(([x, w]) => ({ x, w })))
  assert.deepEqual(of([0, 625], [637, 625], [1274, 625], [1911, 625]), { last: 625, before: 625 })
  assert.deepEqual(of([0, 625], [637, 1262], [1911, 625]), { last: 625, before: 1262 })
  assert.deepEqual(of([0, 1899], [1911, 625], [637, 625], [1274, 625]), { last: 625, before: 625 }, 'a row of wide cards above changes nothing')
  assert.deepEqual(of([0, 625], [1273, 625], [1274, 625], [637, 624]), { last: 625, before: 624 }, 'one point off is the same column')
  assert.deepEqual(of([0, 1000], [0, 1000]), { last: 1000, before: 0 })
})
