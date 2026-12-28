import assert from 'node:assert/strict'
import { test } from 'node:test'
import { lay, type Edge, pack } from './layout.ts'

const box = (id: string) => ({ id, w: 100, h: 30 })

test('what comes first stands left, and nothing covers anything', () => {
  const nodes = 'abcdefgh'.split('').map(box)
  const edges: Edge[] = [
    { from: 'a', to: 'b' }, { from: 'b', to: 'c' }, { from: 'a', to: 'c' }, { from: 'd', to: 'c' }, { from: 'e', to: 'f' },
  ]
  const { x, y, ways } = lay({ kind: 'layers', nodes, edges })
  const at = (id: string) => nodes.findIndex((node) => node.id === id)
  for (const { from, to } of edges) assert.ok(x[at(from)] + 100 < x[at(to)], `${from} is left of ${to}`)
  assert.equal(ways[2]?.length, 2, 'a link that passes a column has a point in it')
  for (let a = 0; a < nodes.length; a++)
    for (let b = 0; b < a; b++) assert.ok(Math.abs(x[a] - x[b]) >= 100 || Math.abs(y[a] - y[b]) >= 30, `${a} and ${b} stand apart`)
})

test('a circle does not hang it', () => {
  const { x } = lay({ kind: 'layers', nodes: ['a', 'b', 'c'].map(box), edges: [{ from: 'a', to: 'b' }, { from: 'b', to: 'c' }, { from: 'c', to: 'a' }] })
  assert.ok(x.every(Number.isFinite))
})

test('a tree of thousands is laid out in time', () => {
  const nodes = Array.from({ length: 5000 }, (_, n) => box(`n${n}`))
  const edges = nodes.slice(1).map((node, n) => ({ from: `n${Math.floor(n / 9)}`, to: node.id }))
  for (const kind of ['tree', 'layers'] as const) {
    const start = performance.now()
    const { y } = lay({ kind, nodes, edges })
    assert.ok(y.every(Number.isFinite))
    assert.ok(performance.now() - start < 5000, kind)
  }
})

test('parts are put together without covering each other, and in the shape of a screen', () => {
  const boxes = [{ width: 300, height: 4000 }, ...Array.from({ length: 60 }, (_, n) => ({ width: 200 + (n % 7) * 90, height: 40 + (n % 5) * 60 }))]
  const places = pack(boxes)
  boxes.forEach((a, n) =>
    boxes.forEach((b, m) => {
      if (n >= m) return
      const [[ax, ay], [bx, by]] = [places[n], places[m]]
      assert.ok(ax + a.width <= bx || bx + b.width <= ax || ay + a.height <= by || by + b.height <= ay, `${n} covers ${m}`)
    }),
  )
  assert.ok(Math.max(...places.map(([, y], n) => y + boxes[n].height)) < 4600)
})
