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

test('seven tasks between the same epic and the same last task fit in one column', () => {
  const work = 'abcdefg'.split('')
  const nodes = ['root', ...work, 'last'].map(box)
  const edges = work.flatMap((id) => [{ from: 'root', to: id }, { from: id, to: 'last' }])
  const { x } = lay({ kind: 'order', nodes, edges, height: 300 })
  assert.equal(new Set(x.slice(1, -1)).size, 1)
})

test('many short chains use the width of the picture, one block for each step', () => {
  const nodes = [box('root')]
  const edges: Edge[] = []
  for (let i = 0; i < 120; i++) {
    nodes.push(box(`a${i}`), box(`b${i}`))
    edges.push({ from: 'root', to: `a${i}` }, { from: `a${i}`, to: `b${i}` })
  }
  const { x, y, width, height, ways } = lay({ kind: 'order', nodes, edges })
  assert.ok(width > height, `${width} by ${height}`)
  const first = [...new Set(x.filter((_, n) => n % 2 === 1))].sort((a, b) => a - b)
  const next = Math.min(...x.filter((_, n) => n > 0 && n % 2 === 0))
  assert.ok(first.length > 1)
  assert.ok(next - first.at(-1)! > first[1] - first[0], 'more space between steps than inside one')
  // Every intervening column is crossed horizontally in a gap between cards.
  for (const way of ways) for (let k = 0; way && k < way.length; k += 4) {
    assert.equal(way[k + 2] - way[k], 100)
    assert.equal(way[k + 1], way[k + 3])
    for (let n = 0; n < nodes.length; n++) if (x[n] === way[k]) assert.ok(way[k + 1] < y[n] || way[k + 1] > y[n] + 30)
  }
  for (let n = 1; n < nodes.length; n += 2) assert.ok(x[0] + 100 < x[n] && x[n] + 100 < x[n + 1])
  for (let a = 0; a < nodes.length; a++)
    for (let b = 0; b < a; b++) assert.ok(Math.abs(x[a] - x[b]) >= 100 || Math.abs(y[a] - y[b]) >= 30)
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

test('a tree with many branches is as wide as a screen, and nothing in it covers anything', () => {
  // A root with 14 branches, each with 3 of its own and work in them.
  const nodes = [box('root')]
  const edges: Edge[] = []
  const add = (id: string, from: string) => (nodes.push(box(id)), edges.push({ from, to: id }))
  for (let a = 0; a < 14; a++) {
    add(`${a}`, 'root')
    for (let b = 0; b < 3; b++) {
      add(`${a}.${b}`, `${a}`)
      for (let c = 0; c < 5 + ((a * b) % 9); c++) add(`${a}.${b}.${c}`, `${a}.${b}`)
    }
  }
  const { x, y, width, height } = lay({ kind: 'tree', nodes, edges })
  assert.ok(width / height > 0.9 && width / height < 3.5, `${width} by ${height}`)
  const at = new Map(nodes.map((node, n) => [node.id, n]))
  for (const { from, to } of edges) assert.ok(x[at.get(from)!] < x[at.get(to)!], `${from} is left of ${to}`)
  for (let a = 0; a < nodes.length; a++)
    for (let b = 0; b < a; b++) assert.ok(Math.abs(x[a] - x[b]) >= 100 || Math.abs(y[a] - y[b]) >= 30, `${nodes[a].id} and ${nodes[b].id} stand apart`)
})

test('on a phone what comes first stands above, and thirty followers stand below it no wider than the screen', () => {
  const followers = Array.from({ length: 30 }, (_, n) => ({ ...box(`f${n}`), h: 40 + (n % 4) * 17 }))
  const nodes = [box('root'), ...followers, box('last'), box('alone'), box('other')]
  const edges: Edge[] = [...followers.map(({ id }) => ({ from: 'root', to: id })), ...followers.slice(0, 9).map(({ id }) => ({ from: id, to: 'last' }))]
  const { x, y, ways } = lay({ kind: 'layers', nodes, edges, across: 2 })
  const at = (id: string) => nodes.findIndex((node) => node.id === id)
  for (const { from, to } of edges) assert.ok(y[at(from)] + nodes[at(from)].h < y[at(to)], `${from} is above ${to}`)
  const own = followers.map(({ id }) => x[at(id)])
  assert.equal(new Set(own).size, 2)
  assert.ok(Math.max(...own) + 100 - Math.min(...own) <= 210)
  for (let a = 0; a < nodes.length; a++)
    for (let b = 0; b < a; b++) assert.ok(Math.abs(x[a] - x[b]) >= 100 || y[a] >= y[b] + nodes[b].h || y[b] >= y[a] + nodes[a].h, `${a} and ${b} stand apart`)
  // Lines run between the columns and not through a card.
  ways.forEach((way, e) => {
    for (let k = 0; way && k < way.length; k += 2)
      nodes.forEach((node, n) => assert.ok(!(way[k] > x[n] && way[k] < x[n] + node.w && way[k + 1] > y[n] && way[k + 1] < y[n] + node.h), `${edges[e].from} to ${edges[e].to} passes ${node.id}`))
  })
})

test('on a phone links of one name stand together and say it once', () => {
  const nodes = ['root', 'a', 'b', 'c', 'd'].map(box)
  const edges: Edge[] = [{ from: 'root', to: 'a', name: 'holds' }, { from: 'root', to: 'b', name: 'calls' }, { from: 'root', to: 'c', name: 'holds' }, { from: 'root', to: 'd', name: 'calls' }]
  const { y, tags } = lay({ kind: 'layers', nodes, edges, across: 2 })
  assert.ok(y[1] === y[3] && y[2] === y[4] && y[1] !== y[2])
  assert.equal(tags!.filter(Boolean).length, 2)
})
