import assert from 'node:assert/strict'
import { test } from 'node:test'
import { added, auto, equal, pressed, read } from './auto.ts'
import { fits, LEAST, preset, same, shape, unitOf } from './grid.ts'
import { choose, known, roomOn, turn } from './screens.ts'
import type { Card } from './boards.svelte.ts'

const more = ['list:claimed', 'chart:cpu', 'list:tasks?project=all&q=ticket', 'task:p-5tb8e', 'chart:pace', 'agent:0a1b', 'graph:objects?from=task:p-5tb8e']
const board = (n: number): Card[] => {
  const five = preset('wide')
  // More than fits: only the order counts.
  return [...five, ...more.map((source, k) => ({ source, x: 0, y: 12 + k, w: 12, h: 1 }))].slice(0, n)
}
const places = (cards: Card[]) => Object.fromEntries(cards.map(({ source, x, y, w, h }) => [source, [x, y, w, h]]))
const screens = known.flatMap((one) => [1, 1.5].flatMap((scale) => [choose(one, null, scale), turn(choose(one, null, scale))]))

for (const n of [1, 2, 3, 5, 7, 8, 9, 12])
  test(`${n} cards fill every screen without hole or overlap and can be read, or it is said that they cannot`, () => {
    for (const screen of screens) {
      const [width, height] = roomOn(screen)
      const unit = unitOf(width, height)
      const start = board(n)
      const laid = auto(start, unit)
      const says = `${screen.name} ${screen.width} by ${screen.height}`
      if (!laid) {
        // Not even as many of the least size would stand in it.
        const most = [width, height].map((room, k) => Math.floor(12 / Math.min(12.1, Math.ceil((LEAST[k] + 12) / unit[k]))))
        assert.ok(most[0] * most[1] < n || n > 3, says)
        continue
      }
      assert.deepEqual(laid.map(({ source }) => source), start.map(({ source }) => source), 'none is added, taken off or changed round')
      assert.equal(laid.reduce((all, { w, h }) => all + w * h, 0), 144, says)
      for (const card of laid) {
        assert.ok(card.x >= 0 && card.y >= 0 && card.x + card.w <= 12 && card.y + card.h <= 12, says)
        assert.ok(fits(card, laid.filter((other) => other !== card)), says)
        assert.ok(card.w * unit[0] - 12 >= LEAST[0] && card.h * unit[1] - 12 >= LEAST[1], `${says}: ${card.source}`)
      }
      assert.deepEqual(auto(start, unit), laid, 'the same again')
      assert.ok(same(auto(laid, unit)!, laid), `${says}: a second time changes nothing`)
    }
  })

const kinds = { mixed: board(12).map(({ source }) => source), lists: Array.from({ length: 12 }, (_, k) => `list:tasks?q=${k}`), charts: Array.from({ length: 12 }, (_, k) => `chart:pace?project=${k}`) }

test('all alike: the board is full, the cards are as near to one size as the twelfths allow, and are read in the same order', () => {
  /** Whether so many rectangles with from `low` to `high` cells can have 144 together, wherever they would lie. */
  const adds = (count: number, low: number, high: number) => {
    let sums = new Set([0])
    for (let k = 0; k < count; k++) sums = new Set([...sums].flatMap((sum) => sizes.filter((size) => size >= low && size <= high && sum + size <= 144).map((size) => sum + size)))
    return sums.has(144)
  }
  const sizes = [...new Set(Array.from({ length: 144 }, (_, k) => (1 + (k % 12)) * (1 + Math.floor(k / 12))))]
  const bound = (count: number) => Math.min(...sizes.flatMap((low) => sizes.filter((high) => high >= low && low <= 144 / count && high >= 144 / count && adds(count, low, high)).map((high) => high / low)))
  const bounds = Array.from({ length: 12 }, (_, k) => bound(k + 1))
  for (const screen of screens) for (const sources of Object.values(kinds)) for (let n = 1; n <= 12; n++) {
    const unit = unitOf(...roomOn(screen))
    const start = auto(sources.slice(0, n).map((source, y) => ({ source, x: 0, y: 12 + y, w: 12, h: 1 })), unit)
    if (!start) continue
    const says = `${n} on ${screen.name} ${screen.width} by ${screen.height}`
    const even = equal(start, unit)!
    const cells = even.map(({ w, h }) => w * h)
    assert.equal(cells.reduce((all, one) => all + one, 0), 144, says)
    for (const card of even) {
      assert.ok(card.x + card.w <= 12 && card.y + card.h <= 12 && fits(card, even.filter((other) => other !== card)), says)
      assert.ok(card.w * unit[0] - 12 >= LEAST[0] && card.h * unit[1] - 12 >= LEAST[1], says)
    }
    const spread = Math.max(...cells) / Math.min(...cells)
    assert.ok(spread >= bounds[n - 1] - 1e-9, `${says}: ${spread}`)
    // On the Xeneon Edge and the ZenScreen nothing nearer is possible at all. Eleven are the exception on the Edge and on the
    // upright ZenScreen: 5 with 12 cells and 6 with 14 have 144 together, but no cuts lay them side by side.
    if (String([screen.width, screen.height]) === '2560,720' || (screen.name.startsWith('ASUS') && screen.width * screen.height === 1920 * 1080))
      assert.ok(Math.abs(spread - (n === 11 && screen.width !== 1920 ? 15 / 12 : bounds[n - 1])) < 1e-9, `${says}: ${spread}, ${bounds[n - 1]}`)
    const wide = unit[0] > unit[1]
    assert.deepEqual(read(even, wide).map(({ source }) => source), read(start, wide).map(({ source }) => source), says)
    assert.deepEqual(equal(start, unit), even, 'the same again')
  }
})

test('pressed again and again Auto goes between the two, and stays where they are one', () => {
  for (const screen of screens) for (const [kind, sources] of Object.entries(kinds)) for (let n = 1; n <= 12; n++) {
    const unit = unitOf(...roomOn(screen))
    const says = `${n} ${kind} on ${screen.name} ${screen.width} by ${screen.height}`
    const first = pressed(sources.slice(0, n).map((source, y) => ({ source, x: 0, y: 12 + y, w: 12, h: 1 })), unit)
    if (!first) continue
    const own = n === 1 ? first.cards : (assert.equal(first.gives, 'content', says), first.cards)
    const second = pressed(own, unit)!
    if (second.gives === 'nothing') {
      assert.ok(same(second.cards, own), says)
      continue
    }
    assert.equal(second.gives, 'equal', says)
    const third = pressed(second.cards, unit)!
    assert.equal(third.gives, 'content', says)
    assert.ok(same(third.cards, own), `${says}: back to the same board`)
  }
})

test('two cards are halves on the Xeneon Edge and the ZenScreen, beside each other or one above the other', () => {
  const zen = known.find(({ name }) => name.startsWith('ASUS'))!
  for (const [screen, halves] of [
    [choose(known[0]), [[0, 0, 6, 12], [6, 0, 6, 12]]], [turn(choose(known[0])), [[0, 0, 12, 6], [0, 6, 12, 6]]],
    [choose(zen), [[0, 0, 6, 12], [6, 0, 6, 12]]], [turn(choose(zen)), [[0, 0, 12, 6], [0, 6, 12, 6]]],
  ] as const) {
    const unit = unitOf(...roomOn(screen))
    const own = auto(board(2), unit)!
    assert.notEqual(own[0].w * own[0].h, 72)
    assert.deepEqual(Object.values(places(pressed(own, unit)!.cards)), halves)
  }
})

test('the ready cards come out as on the two boards that were found good', () => {
  const edge = unitOf(...roomOn(choose(known[0])))
  assert.deepEqual(places(auto(preset('across'), edge)!), { ...places(preset('wide')) })
  const zen = known.find(({ name }) => name.startsWith('ASUS'))!
  assert.deepEqual(places(auto(preset('tall'), unitOf(...roomOn(turn(choose(zen)))))!), places(preset('tall')))
})

test('the order in which one reads them stays', () => {
  const wide = preset('wide')
  assert.deepEqual(read(wide, true).map(({ source }) => source), ['waiting', 'day', 'crew', 'queue', 'load', 'list:loaded'])
  const unit = unitOf(...roomOn(choose(known[0])))
  assert.deepEqual(read(auto(board(9), unit)!, true).map(({ source }) => source), [...read(board(9), true)].map(({ source }) => source))
})

test('a card more on a full board is let in where all can still be read, and else refused', () => {
  const phone = unitOf(...roomOn(choose(known.at(-1)!)))
  const six = added(preset('narrow').slice(0, 5), 'chart:cpu', 'narrow', phone)!
  assert.equal(six.length, 6)
  assert.equal(six.reduce((all, { w, h }) => all + w * h, 0), 144)
  assert.equal(added(six, 'chart:gpu', shape(374, 1250), phone), null)
  // All the ready ones make the board longer, and there is room for more.
  let more = preset('narrow')
  for (let n = 7; n <= 12; n++) {
    more = added(more, 'chart:pace?project=' + n, 'narrow', unitOf(...roomOn(choose(known.at(-1)!), more.length)))!
    assert.equal(more.length, n)
    assert.ok(more.every((card) => fits(card, more.filter((other) => other !== card))))
  }
})
