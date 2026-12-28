import assert from 'node:assert/strict'
import { test } from 'node:test'
import { choose, known, roomOn, turn, upright } from './screens.ts'

test('a screen is turned to its own numbers and back, and the next one chosen stands the same way', () => {
  const [edge, small] = known
  const across = choose(edge)
  assert.deepEqual(across, { name: 'Corsair Xeneon Edge', width: 2560, height: 720 })
  assert.deepEqual(turn(across), { name: 'Corsair Xeneon Edge', width: 720, height: 2560 })
  assert.deepEqual(choose(small, turn(across)), { name: 'Xeneon Edge widget, Small', width: 696, height: 416 })
  for (const one of known) for (const screen of [choose(one), turn(choose(one))]) {
    assert.deepEqual(turn(turn(screen)), screen)
    assert.notEqual(upright(turn(screen)), upright(screen))
  }
  assert.ok(upright(choose(known.at(-1)!)), 'a phone stands')
  assert.deepEqual([roomOn(across), roomOn(choose(small))], [[2532, 654], [840, 344]], 'only a widget has the board alone')
  assert.deepEqual(turn({ name: 'Mine', width: 1000, height: 300 }), { name: 'Mine', width: 300, height: 1000 })
})
