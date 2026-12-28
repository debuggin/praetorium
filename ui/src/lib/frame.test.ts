import assert from 'node:assert/strict'
import { test } from 'node:test'
import { around, BUTTONS, frame, free, MAP, onScreen, sees } from './frame.ts'
import { lay } from './layout.ts'

// A chain of fifteen steps through a graph with much beside it, laid out as the page does it.
const box = (id: string) => ({ id, w: 220, h: 62 })
const chain = Array.from({ length: 15 }, (_, n) => `c${n}`)
const nodes = [...chain, ...Array.from({ length: 400 }, (_, n) => `n${n}`)].map(box)
const edges = [...chain.slice(1).map((to, n) => ({ from: chain[n], to })), ...Array.from({ length: 400 }, (_, n) => ({ from: n % 3 ? `n${Math.floor(n / 3)}` : chain[n % 14], to: `n${n}` })).filter(({ from, to }) => from !== to)]
const { x, y } = lay({ kind: 'layers', nodes, edges })
const boxes = chain.map((_, n) => ({ x: x[n], y: y[n], w: 220, h: 62 }))

// The picture at 1280, 1600 and 3840 wide, each alone and beside an open panel, and in a narrow window.
const sizes = [[950, 560], [710, 600], [1282, 766], [900, 800], [3560, 1900], [2900, 1900], [600, 500]].map(([w, h]) => ({ w, h }))

test('a chain ends whole in the free part of the picture, under nothing that lies over it, and as large as fits', () => {
  for (const size of sizes) {
    const parts = free(size, true)
    const eye = frame(around(boxes), parts, { x: 20, y: 20 }, 1.15)
    const seen = boxes.map((one) => onScreen(one, eye))
    for (const one of seen) {
      assert.ok(one.x >= 19 && one.y >= 19 && one.x + one.w <= size.w - 19 && one.y + one.h <= size.h - BUTTONS.h - 19, `inside at ${size.w}`)
      if (size.w > 2 * MAP.w && size.h > 2 * MAP.h) assert.ok(one.x + one.w <= size.w - MAP.w || one.y + one.h <= size.h - MAP.h, `not under the small map at ${size.w}`)
    }
    assert.ok(sees(around(boxes), eye, parts))
    assert.ok(!sees(around(boxes), { ...eye, k: eye.k * 1.25 }, parts), `as large as fits at ${size.w}`)
  }
})

test('one thing is not brought nearer than asked, and stands in the middle of the free part', () => {
  const [part] = free({ w: 1000, h: 600 }, false)
  const eye = frame({ x: 5000, y: 300, w: 220, h: 62 }, [part], { x: 20, y: 20 }, 0.9)
  const { x, y, w, h } = onScreen({ x: 5000, y: 300, w: 220, h: 62 }, eye)
  assert.equal(eye.k, 0.9)
  assert.deepEqual([Math.round(x + w / 2), Math.round(y + h / 2)], [500, (600 - BUTTONS.h) / 2])
})
