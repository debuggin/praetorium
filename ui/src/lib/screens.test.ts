import assert from 'node:assert/strict'
import { test } from 'node:test'
import { choose, known, roomOn, scaleOf, turn, upright } from './screens.ts'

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
  assert.deepEqual([roomOn(across), roomOn(choose(small))], [[2536, 696], [840, 344]], 'round the cards is the space between them, and none in a widget')
  assert.deepEqual(turn({ name: 'Mine', width: 1000, height: 300 }), { name: 'Mine', width: 300, height: 1000 })
})

test('a scale of the system takes room from monitors only, and is told from the size alone', () => {
  for (const one of known) for (const scale of [1, 1.25, 1.5]) for (const screen of [choose(one, null, scale), turn(choose(one, null, scale))]) {
    const plain = upright(screen) ? one.upright : one.across
    assert.deepEqual([screen.width, screen.height], one.monitor ? plain.map((n) => Math.round(n / scale)) : plain)
    assert.equal(scaleOf(screen), one.monitor ? scale : null)
    assert.deepEqual(turn(turn(screen)), screen)
  }
  assert.deepEqual(choose(known[0], null, 1.25), { name: 'Corsair Xeneon Edge', width: 2048, height: 576 })
})
