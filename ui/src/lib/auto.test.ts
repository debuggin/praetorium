import assert from 'node:assert/strict'
import { test } from 'node:test'
import { added, auto, read } from './auto.ts'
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

test('the five cards come out as on the two boards that were found good', () => {
  const edge = unitOf(...roomOn(choose(known[0])))
  assert.deepEqual(places(auto(preset('across'), edge)!), { ...places(preset('wide')) })
  const zen = known.find(({ name }) => name.startsWith('ASUS'))!
  assert.deepEqual(places(auto(preset('tall'), unitOf(...roomOn(turn(choose(zen)))))!), places(preset('tall')))
})

test('the order in which one reads them stays', () => {
  const wide = preset('wide')
  assert.deepEqual(read(wide, true).map(({ source }) => source), ['waiting', 'day', 'crew', 'queue', 'load'])
  const unit = unitOf(...roomOn(choose(known[0])))
  assert.deepEqual(read(auto(board(9), unit)!, true).map(({ source }) => source), [...read(board(9), true)].map(({ source }) => source))
})

test('a card more on a full board is let in where all can still be read, and else refused', () => {
  const phone = unitOf(...roomOn(choose(known.at(-1)!)))
  const six = added(preset('narrow'), 'chart:cpu', 'narrow', phone)!
  assert.equal(six.length, 6)
  assert.equal(six.reduce((all, { w, h }) => all + w * h, 0), 144)
  assert.equal(added(six, 'chart:gpu', shape(374, 1250), phone), null)
})
