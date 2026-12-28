// Lays graphs out. It runs in a worker, so that the page never waits for it.

export type Node = { id: string; w: number; h: number; group?: string }
export type Edge = { from: string; to: string; name?: string }
export type Asked = { kind: 'order' | 'layers' | 'tree' | 'web'; nodes: Node[]; edges: Edge[]; rootLast?: boolean; /** Height of the order graph at full size. */ height?: number; /** Room between the columns, for links that carry names. */ gap?: number; /** On a phone: what comes first stands above, and so many nodes stand beside each other at most. */ across?: number }
export type Laid = { x: Float64Array; y: Float64Array; ways: (Float64Array | null)[]; width: number; height: number; /** Where the name of a link stands that says it for a whole block; null when it is said there already. */ tags?: ([number, number] | null | undefined)[] }

const GAP = { x: 84, y: 12, part: 46 }

export const lay = (asked: Asked): Laid => (asked.across ? down(asked.nodes, asked.edges, asked.across) : level(asked))

/** From above to below, for a narrow screen. All that comes after the same things stands in one block of a few columns, so
    that a node with very many followers has them all below it and not in one row far to the sides; so does what begins
    before the same things. Within a block what is linked by the same name stands together. */
function down(nodes: Node[], edges: Edge[], most: number): Laid {
  const at = new Map(nodes.map((node, n) => [node.id, n]))
  type Near = { end: string; name: string }[]
  const [before, after] = [nodes.map((): Near => []), nodes.map((): Near => [])]
  for (const { from, to, name = '' } of edges) before[at.get(to)!].push({ end: from, name }), after[at.get(from)!].push({ end: to, name })
  const each = (all: Near, of: 'end' | 'name') => [...new Set(all.map((one) => one[of]))].sort().join()
  const ends = nodes.map((_, n) => (before[n].length ? `<${each(before[n], 'end')}` : `>${each(after[n], 'end')}`))
  const names = nodes.map((_, n) => each(before[n].length ? before[n] : after[n], 'name'))
  const [x, y] = [new Float64Array(nodes.length), new Float64Array(nodes.length)]
  /** Beside which column a line runs down to a node, whether it can come to it at once, and where the name of its part stands. */
  const spots = nodes.map(() => ({ block: 0, lane: 0, first: true, last: true, over: 0, under: 0 }))
  const blocks = [...Map.groupBy(nodes.keys(), (n) => ends[n]).values()].map((mixed, block) => {
    // What goes on stands last, so that its lines are short.
    const all = mixed.sort((a, b) => Number(before[a].length && after[a].length) - Number(before[b].length && after[b].length))
    const wide = Math.max(...all.map((n) => nodes[n].w))
    const w = Math.min(most, all.length) * (wide + BLOCK.x) - BLOCK.x
    const parts = [...Map.groupBy(all, (n) => names[n]).values()]
    const said = parts.some(([n]) => names[n]) && all.length > 1
    const [head, foot] = ends[all[0]].startsWith('<') ? [said ? BLOCK.head : 0, 0] : [0, said ? BLOCK.head : 0]
    let top = 0
    for (const [p, part] of parts.entries()) {
      const over = top + head / 2 - 4
      top += head
      for (let k = 0; k < part.length; k += most) {
        const row = part.slice(k, k + most)
        row.forEach((n, column) => {
          ;[x[n], y[n]] = [column * (wide + BLOCK.x), top]
          const lane = x[n] + (column < Math.floor(Math.min(most, all.length) / 2) ? wide + BLOCK.x / 2 : -BLOCK.x / 2)
          Object.assign(spots[n], { block, lane, first: !p && !k, last: p === parts.length - 1 && k + most >= part.length, over })
        })
        top += Math.max(...row.map((n) => nodes[n].h)) + BLOCK.y
      }
      top += foot
      for (const n of part) spots[n].under = top - BLOCK.y - foot / 2 + 4
    }
    return { w, h: top - BLOCK.y, head, foot }
  })
  const joined = new Map<string, number>()
  const between: Edge[] = []
  const line = edges.map(({ from, to }) => {
    const key = `${spots[at.get(from)!].block}>${spots[at.get(to)!].block}`
    if (!joined.has(key)) joined.set(key, between.push({ from: key.split('>')[0], to: key.split('>')[1] }) - 1)
    return joined.get(key)!
  })
  // The same picture with its sides exchanged, before and after.
  const laid = level({ kind: 'layers', nodes: blocks.map(({ w, h }, b) => ({ id: String(b), w: h, h: w })), edges: between, gap: edges.some(({ name }) => name) ? BLOCK.named : BLOCK.gap }, true)
  spots.forEach(({ block }, n) => ((x[n] += laid.y[block]), (y[n] += laid.x[block])))
  const heard = new Set<string>()
  const tags: Laid['tags'] = []
  const ways = edges.map(({ from, to, name }, e) => {
    const [a, b] = [at.get(from)!, at.get(to)!]
    const [out, into] = [spots[a], spots[b]]
    const [ax, ay, bx, by] = [laid.y[out.block], laid.x[out.block], laid.y[into.block], laid.x[into.block]]
    const way: number[] = []
    if (!out.last) way.push(ax + out.lane, y[a] + nodes[a].h + BLOCK.y - 4, ax + out.lane, ay + blocks[out.block].h)
    const through = laid.ways[line[e]]
    for (let k = 0; through && k < through.length; k += 2) way.push(through[k + 1], through[k])
    if (!into.first) way.push(bx + into.lane, by, bx + into.lane, y[b] - BLOCK.y + 4)
    if (name && (blocks[into.block].head || blocks[out.block].foot)) {
      const [spot, tx, ty] = blocks[into.block].head ? [into, bx, by + into.over] : [out, ax, ay + out.under]
      const key = `${line[e]} ${ty} ${name}`
      tags[e] = heard.has(key) ? null : [tx + blocks[spot.block].w / 2, ty]
      heard.add(key)
    }
    return way.length ? Float64Array.from(way) : null
  })
  return { x, y, ways, width: laid.height, height: laid.width, tags }
}
const BLOCK = { x: 10, y: 26, gap: 44, named: 58, head: 28 }

function level({ kind, nodes, edges, gap = GAP.x, height = 0, rootLast }: Asked, close = false): Laid {
  const x = new Float64Array(nodes.length)
  const y = new Float64Array(nodes.length)
  const ways: (Float64Array | null)[] = edges.map(() => null)
  const at = new Map(nodes.map((node, n) => [node.id, n]))
  const pairs = edges.map((edge) => [at.get(edge.from) ?? -1, at.get(edge.to) ?? -1] as const)
  if (kind === 'web') web(nodes, pairs, x, y)
  else if (kind === 'tree') tree(nodes, pairs, x, y, ways)
  else layers(nodes, pairs, x, y, ways, gap, close ? 'close' : rootLast ? 'last' : kind, height)
  let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity]
  nodes.forEach((node, n) => {
    left = Math.min(left, x[n])
    top = Math.min(top, y[n])
    right = Math.max(right, x[n] + node.w)
    bottom = Math.max(bottom, y[n] + node.h)
  })
  if (!nodes.length) return { x, y, ways, width: 0, height: 0 }
  for (let n = 0; n < nodes.length; n++) {
    x[n] -= left
    y[n] -= top
  }
  for (const way of ways) for (let k = 0; way && k < way.length; k += 2) (way[k] -= left), (way[k + 1] -= top)
  return { x, y, ways, width: right - left, height: bottom - top }
}

/** The parts of a graph that hang together, the largest first. */
function parts(count: number, pairs: (readonly [number, number])[]) {
  const top = Int32Array.from({ length: count }, (_, n) => n)
  const find = (n: number) => {
    while (top[n] !== n) n = top[n] = top[top[n]]
    return n
  }
  for (const [a, b] of pairs) if (a >= 0 && b >= 0) top[find(a)] = find(b)
  const found = new Map<number, number[]>()
  for (let n = 0; n < count; n++) {
    const root = find(n)
    if (!found.has(root)) found.set(root, [])
    found.get(root)!.push(n)
  }
  return [...found.values()].sort((a, b) => b.length - a.length)
}

/**
 * What comes first stands left. Each part is laid out by itself: columns by the longest way to a node, then the order in
 * the columns by the middle of a node's neighbours, with a place kept in between for links that pass a column.
 */
type Columns = 'layers' | 'order' | 'last' | 'close'
function layers(nodes: Node[], pairs: (readonly [number, number])[], x: Float64Array, y: Float64Array, ways: (Float64Array | null)[], gap: number, how: Columns, height: number) {
  const all = parts(nodes.length, pairs)
  const linked = all.filter((part) => part.length > 1)
  const single = all.filter((part) => part.length === 1).map(([n]) => n)
  const of = new Int32Array(nodes.length)
  linked.forEach((part, p) => part.forEach((n) => (of[n] = p)))
  const inside: number[][] = linked.map(() => [])
  pairs.forEach(([a, b], e) => a >= 0 && b >= 0 && a !== b && inside[of[a]]?.push(e))
  const boxes = linked.map((part, p) => ({ part, edges: inside[p], ...one(nodes, part, inside[p], pairs, x, y, ways, gap, how, height) }))
  // What has no link stands in a block of its own, by the group it is in.
  if (single.length) {
    single.sort((a, b) => (nodes[a].group ?? '').localeCompare(nodes[b].group ?? '') || a - b)
    const [w, h] = [Math.max(...single.map((n) => nodes[n].w)) + 14, Math.max(...single.map((n) => nodes[n].h)) + 10]
    const columns = Math.max(1, Math.round(Math.sqrt((single.length * h * SCREEN) / w)))
    single.forEach((n, k) => ((x[n] = (k % columns) * w), (y[n] = Math.floor(k / columns) * h)))
    boxes.push({ part: single, edges: [], width: Math.min(columns, single.length) * w, height: Math.ceil(single.length / columns) * h })
  }
  pack(boxes).forEach(([left, top], b) => {
    for (const n of boxes[b].part) (x[n] += left), (y[n] += top)
    for (const e of boxes[b].edges) for (let k = 0; ways[e] && k < ways[e]!.length; k += 2) (ways[e]![k] += left), (ways[e]![k + 1] += top)
  })
}

/** The shape of the picture a graph is made for: so many times as wide as high. */
const SCREEN = 1.75

/** Puts boxes together so that all of them, seen at once on a screen, are as large as can be. */
export function pack(boxes: { width: number; height: number }[]): [number, number][] {
  const order = boxes.map((_, b) => b).sort((a, b) => boxes[b].height - boxes[a].height || boxes[b].width - boxes[a].width)
  const gap = GAP.part * 1.6
  const within = (wide: number) => {
    const places: [number, number][] = []
    // The lower edge of what stands already, from left to right; each box goes where it can stand highest.
    let edge = [{ x: 0, y: 0 }]
    let [right, bottom] = [0, 0]
    for (const b of order) {
      const [w, h] = [boxes[b].width + gap, boxes[b].height + gap]
      let best = { x: 0, y: Infinity }
      for (const { x } of edge) {
        if (x && x + w > wide) continue
        const y = Math.max(...edge.filter((step, k) => step.x < x + w && (edge[k + 1]?.x ?? Infinity) > x).map((step) => step.y))
        if (y < best.y) best = { x, y }
      }
      places[b] = [best.x, best.y]
      const end = best.x + w
      const after = edge.findLast((step) => step.x <= end)!.y
      edge = [...edge.filter((step) => step.x < best.x), { x: best.x, y: best.y + h }, ...(edge.some((step) => step.x === end) ? [] : [{ x: end, y: after }]), ...edge.filter((step) => step.x >= end)]
      right = Math.max(right, end)
      bottom = Math.max(bottom, best.y + h)
    }
    return { places, size: Math.max(right, bottom * SCREEN) }
  }
  const widest = Math.max(0, ...boxes.map((box) => box.width)) + gap
  const area = boxes.reduce((sum, box) => sum + (box.width + gap) * (box.height + gap), 0)
  const tries = [0.8, 1, 1.15, 1.3, 1.5, 1.8, 2.2].map((more) => within(Math.max(widest, Math.sqrt(area * SCREEN) * more)))
  return tries.sort((a, b) => a.size - b.size)[0].places
}

type Spot = { n: number; h: number; before: Spot[]; after: Spot[]; x: number; y: number; place: number }
function one(
  nodes: Node[], part: number[], edges: number[], pairs: (readonly [number, number])[],
  x: Float64Array, y: Float64Array, ways: (Float64Array | null)[], gap: number, how: Columns, height: number,
) {
  // Columns. A circle cannot be in pensum; in other graphs the link that closes one is passed over here.
  const next = new Map<number, number[]>(part.map((n) => [n, []]))
  for (const e of edges) next.get(pairs[e][0])!.push(pairs[e][1])
  // Walk out from the root in either picture. The work itself always runs to the right.
  const first = how === 'order', rootLast = how === 'last'
  const into = new Set(edges.map((e) => pairs[e][1]))
  const walk = rootLast ? new Map<number, number[]>(part.map((n) => [n, []])) : next
  if (rootLast) for (const e of edges) walk.get(pairs[e][1])!.push(pairs[e][0])
  const roots = rootLast ? part.filter((n) => !next.get(n)!.length) : first ? part.filter((n) => !into.has(n)) : []
  const column = new Map<number, number>()
  const seen = new Map<number, 1 | 2>()
  const order: number[] = []
  for (const root of roots.length ? [...roots, ...part] : part) {
    if (seen.has(root)) continue
    const path: [number, number][] = [[root, 0]]
    seen.set(root, 1)
    while (path.length) {
      const top = path[path.length - 1]
      const to = walk.get(top[0])![top[1]++]
      if (to === undefined) {
        seen.set(top[0], 2)
        order.push(top[0])
        path.pop()
      } else if (!seen.has(to)) {
        seen.set(to, 1)
        path.push([to, 0])
      }
    }
  }
  if (!rootLast) order.reverse()
  const rank = new Map(order.map((n, k) => [n, k]))
  const limit = Math.ceil(Math.sqrt(part.length))
  const rows: number[] = []
  for (const n of order) {
    let own = column.get(n) ?? 0
    if (rootLast) {
      while (rows[own] >= limit) own++
      rows[own] = (rows[own] ?? 0) + 1
    }
    column.set(n, own)
    for (const to of next.get(n)!) if (rank.get(to)! > rank.get(n)!) column.set(to, Math.max(column.get(to) ?? 0, own + 1))
  }
  const within = new Set<number>()
  if (first) {
    // Keep a step together. Only a tall one needs several columns, close to one another.
    const fit = Math.floor((height + GAP.y) / (nodes[part[0]].h + GAP.y))
    const steps = Map.groupBy(order, (n) => column.get(n)!)
    let left = 0
    for (let k = 0; k < steps.size; k++) {
      const step = steps.get(k)!
      const count = Math.ceil(step.length / Math.max(fit, limit))
      const rows = Math.ceil(step.length / count)
      step.forEach((n, i) => column.set(n, left + Math.floor(i / rows)))
      for (let c = 1; c < count; c++) within.add(left + c)
      left += count
    }
  } else {
    // A node without anything before it stands right beside what needs it.
    for (const n of part) {
      const tos = next.get(n)!.filter((to) => rank.get(to)! > rank.get(n)!)
      if (!into.has(n) && tos.length) column.set(n, Math.min(...tos.map((to) => column.get(to)!)) - 1)
    }
  }
  const spot = (n: number, h: number): Spot => ({ n, h, before: [], after: [], x: 0, y: 0, place: 0 })
  const columns: Spot[][] = Array.from({ length: Math.max(...part.map((n) => column.get(n)!)) + 1 }, () => [])
  const spots = new Map<number, Spot>()
  for (const n of part) {
    const own = spot(n, nodes[n].h)
    spots.set(n, own)
    columns[column.get(n)!].push(own)
  }
  const passing = new Map<number, Spot[]>()
  const join = (a: Spot, b: Spot) => (a.after.push(b), b.before.push(a))
  for (const e of edges) {
    let [a, b] = pairs[e]
    if (column.get(a)! > column.get(b)!) [a, b] = [b, a]
    const through: Spot[] = []
    let last = spots.get(a)!
    for (let c = column.get(a)! + 1; c < column.get(b)!; c++) {
      // Links from the same item can share the way through a long step until they part.
      let between = first ? last.after.find((s) => s.n < 0) : undefined
      if (!between) {
        between = spot(-1, first ? 0 : 6)
        columns[c].push(between)
        join(last, between)
      }
      through.push(between)
      last = between
    }
    if (column.get(a) !== column.get(b)) join(last, spots.get(b)!)
    passing.set(e, through)
  }
  const middle = (all: Spot[], of: (spot: Spot) => number) => {
    if (!all.length) return NaN
    if (all.length === 1) return of(all[0])
    if (all.length === 2) return (of(all[0]) + of(all[1])) / 2
    const sorted = all.map(of).sort((a, b) => a - b)
    const half = sorted.length >> 1
    return sorted.length % 2 ? sorted[half] : (sorted[half - 1] + sorted[half]) / 2
  }
  const number = (spots: Spot[]) => spots.forEach((spot, k) => (spot.place = k))
  columns.forEach(number)
  for (let sweep = 0; sweep < 10; sweep++) {
    const down = sweep % 2 === 0
    for (const spots of down ? columns : columns.toReversed()) {
      // Neighbours are in the next column, so this column can hold its own sort keys.
      for (const spot of spots) {
        const neighbours = down ? spot.before : spot.after
        if (neighbours.length) spot.place = middle(neighbours, (s) => s.place)
      }
      spots.sort((a, b) => a.place - b.place)
      number(spots)
    }
  }
  // Heights: each wants to stand beside its neighbours; who stands in the way is moved up or down, half each.
  // The order and the neighbours stay the same through all the sweeps.
  const rowsOf = columns.map((spots) => {
    let top = 0
    return spots.map((spot) => {
      spot.y = top
      top += first && spot.n < 0 ? 4 : spot.h + GAP.y
      return { spot, offset: spot.y, near: [...spot.before, ...spot.after] }
    })
  })
  const centre = (spot: Spot) => spot.y + spot.h / 2
  for (let sweep = 0; sweep < 14; sweep++) {
    for (const column of sweep % 2 ? rowsOf.toReversed() : rowsOf) {
      // Runs of spots that touch take the mean of what they want.
      const runs: { from: number; to: number; at: number; sum: number }[] = []
      column.forEach(({ spot, offset, near }, k) => {
        const target = middle(near, centre)
        const at = (Number.isNaN(target) ? spot.y : target - spot.h / 2) - offset
        let run = { from: k, to: k, at, sum: at }
        while (runs.length && runs[runs.length - 1].at > run.at) {
          const last = runs.pop()!
          const sum = last.sum + run.sum
          run = { from: last.from, to: k, sum, at: sum / (k - last.from + 1) }
        }
        runs.push(run)
      })
      for (const run of runs) for (let k = run.from; k <= run.to; k++) column[k].spot.y = run.at + column[k].offset
    }
  }
  const widths = columns.map((spots) => Math.max(0, ...spots.map((spot) => (spot.n < 0 ? 0 : nodes[spot.n].w))))
  const lefts: number[] = []
  // Even within one step the curve needs 18 at either end.
  widths.reduce((left, width, c) => (lefts.push(left), left + width + (within.has(c + 1) ? 36 : gap)), 0)
  const top = Math.min(...columns.flat().map((spot) => spot.y))
  let bottom = 0
  columns.forEach((spots, c) => {
    for (const spot of spots) {
      spot.y -= top
      bottom = Math.max(bottom, spot.y + spot.h)
      spot.x = lefts[c] + (spot.n < 0 ? widths[c] / 2 : 0)
      if (spot.n >= 0) y[spot.n] = spot.y
    }
  })
  if (how === 'close') nearer(columns, (spot) => (spot.n < 0 ? 0 : nodes[spot.n].w), gap)
  let right = 0
  for (const spot of columns.flat()) if (spot.n >= 0) (x[spot.n] = spot.x), (right = Math.max(right, spot.x + nodes[spot.n].w))
  for (const [e, through] of passing) {
    if (!through.length) continue
    // Cross a column between cards. The curves on either side stay in the gaps.
    const half = nodes[part[0]].w / 2
    ways[e] = Float64Array.from(through.flatMap((spot) => first ? [spot.x - half, spot.y, spot.x + half, spot.y] : [spot.x, spot.y + spot.h / 2]))
    if (column.get(pairs[e][0])! > column.get(pairs[e][1])!) ways[e] = turned(ways[e]!)
  }
  return { width: right, height: bottom }
}

/** Columns of very unlike widths are left: each spot moves to what comes before it, as far as nothing stands in its way. */
function nearer(columns: Spot[][], wide: (spot: Spot) => number, gap: number) {
  const beside = (a: Spot, b: Spot) => a.y < b.y + b.h + GAP.y / 2 && b.y < a.y + a.h + GAP.y / 2
  const room = (a: Spot, b: Spot) => (a.n < 0 || b.n < 0 ? 16 : gap)
  const placed: Spot[] = []
  for (const spots of columns) {
    for (const spot of spots) {
      spot.x = 0
      for (const one of placed) if (beside(one, spot) || spot.before.includes(one)) spot.x = Math.max(spot.x, one.x + wide(one) + room(one, spot))
    }
    placed.push(...spots)
  }
  // What waits for nothing stands right before what needs it.
  for (const spot of placed.toReversed()) {
    if (spot.before.length || !spot.after.length) continue
    const after = placed.filter((one) => one !== spot && one.x >= spot.x + wide(spot) && (beside(one, spot) || spot.after.includes(one)))
    spot.x = Math.max(spot.x, Math.min(...after.map((one) => one.x - room(one, spot))) - wide(spot))
  }
}

function turned(way: Float64Array) {
  const back = new Float64Array(way.length)
  for (let k = 0; k < way.length; k += 2) (back[way.length - 2 - k] = way[k]), (back[way.length - 1 - k] = way[k + 1])
  return back
}

/** Links lead from what holds to what it holds. What holds nothing itself stands in a block beside its holder; the blocks
    of those that hold something stand below in as many columns as make the whole fit a screen best. */
function tree(nodes: Node[], pairs: (readonly [number, number])[], x: Float64Array, y: Float64Array, ways: (Float64Array | null)[]) {
  const below: number[][] = nodes.map(() => [])
  const held = new Uint8Array(nodes.length)
  const edge = new Map<number, number>()
  pairs.forEach(([a, b], e) => a >= 0 && b >= 0 && a !== b && !held[b] && (below[a].push(b), (held[b] = 1), edge.set(b, e)))
  /** Over a large part there is room for its name, to be read from far away. */
  const NAME = 170
  type Block = { count: number; width: number; height: number; put: (left: number, top: number) => void }
  const block = (n: number): Block => {
    const own = nodes[n]
    const leaves = below[n].filter((b) => !below[b].length)
    const branches = below[n].filter((b) => below[b].length).map((b) => ({ b, ...block(b) }))
    const inner = own.w + GAP.x
    const [w, h] = [Math.max(0, ...leaves.map((b) => nodes[b].w)) + 14, Math.max(0, ...leaves.map((b) => nodes[b].h)) + 8]
    const across = Math.max(1, Math.min(8, Math.round(Math.sqrt((leaves.length * h * SCREEN) / w))))
    const leafy = leaves.length ? Math.ceil(leaves.length / across) * h : 0
    const start = Math.max(own.h + 24, leaves.length ? leafy + 24 : 0)
    // The branches run down one column after the other, in their order.
    const fill = (most: number) => {
      const columns: { width: number; height: number; of: { branch: (typeof branches)[number]; top: number }[] }[] = []
      for (const branch of branches) {
        let last = columns.at(-1)
        if (!last || (last.height && last.height + branch.height > most)) columns.push((last = { width: 0, height: 0, of: [] }))
        if (branch.count > Math.max(12, nodes.length * 0.025)) last.height += NAME
        last.of.push({ branch, top: last.height })
        last.height += branch.height + GAP.part
        last.width = Math.max(last.width, branch.width)
      }
      const width = columns.reduce((sum, column) => sum + column.width + GAP.x, 0)
      const height = Math.max(0, ...columns.map((column) => column.height))
      return { columns, width, height, size: Math.max(width + inner, (height + start) * SCREEN) }
    }
    const tall = branches.reduce((sum, { height }) => sum + height + GAP.part, 0)
    const highest = Math.max(0, ...branches.map(({ height }) => height))
    const tries = Array.from({ length: Math.min(12, branches.length) }, (_, n) => fill(Math.max(highest, (tall / (n + 1)) * 1.08)))
    const best = tries.sort((a, b) => a.size - b.size)[0]
    return {
      count: branches.reduce((sum, { count }) => sum + count, 1 + leaves.length),
      width: Math.max(own.w, leaves.length ? inner + Math.min(across, leaves.length) * w : 0, best ? inner + best.width - GAP.x : 0),
      height: Math.max(own.h, leafy, best ? start + best.height - GAP.part : 0),
      put(left, top) {
        ;(x[n] = left), (y[n] = top)
        leaves.forEach((b, k) => ((x[b] = left + inner + (k % across) * w), (y[b] = top + Math.floor(k / across) * h)))
        let at = left + inner
        for (const { width, of } of best?.columns ?? []) {
          for (const { branch, top: down } of of) {
            branch.put(at, top + start + down)
            // Its line goes along under the leaves and comes down before its column.
            ways[edge.get(branch.b)!] = Float64Array.of(at - GAP.x + 20, top + start - 12)
          }
          at += width + GAP.x
        }
      },
    }
  }
  const roots = nodes.map((_, n) => n).filter((n) => !held[n])
  const blocks = roots.filter((n) => below[n].length).map(block)
  const single = roots.filter((n) => !below[n].length)
  if (single.length) {
    const [w, h] = [Math.max(...single.map((n) => nodes[n].w)) + 14, Math.max(...single.map((n) => nodes[n].h)) + 10]
    const across = Math.max(1, Math.round(Math.sqrt((single.length * h * SCREEN) / w)))
    blocks.push({
      count: single.length,
      width: Math.min(across, single.length) * w, height: Math.ceil(single.length / across) * h,
      put: (left, top) => single.forEach((n, k) => ((x[n] = left + (k % across) * w), (y[n] = top + Math.floor(k / across) * h))),
    })
  }
  pack(blocks).forEach(([left, top], b) => blocks[b].put(left, top))
}

/** Things linked without an order: they push each other away, and links pull. Far ones are met by the cells of a grid. */
function web(nodes: Node[], pairs: (readonly [number, number])[], x: Float64Array, y: Float64Array) {
  const count = nodes.length
  const links = pairs.filter(([a, b]) => a >= 0 && b >= 0 && a !== b)
  const degree = new Float64Array(count)
  for (const [a, b] of links) degree[a]++, degree[b]++
  // A sunflower's order: even, and the same each time.
  const spread = 46
  const ranked = Array.from({ length: count }, (_, n) => n).sort((a, b) => degree[b] - degree[a])
  ranked.forEach((n, k) => {
    const [far, turn] = [spread * Math.sqrt(k + 0.5), k * 2.399963]
    ;(x[n] = far * Math.cos(turn)), (y[n] = far * Math.sin(turn))
  })
  const [dx, dy] = [new Float64Array(count), new Float64Array(count)]
  const reach = 170
  const rounds = 220
  for (let round = 0; round < rounds; round++) {
    dx.fill(0)
    dy.fill(0)
    const cells = new Map<number, number[]>()
    const cell = (n: number) => Math.floor(x[n] / reach) * 100_003 + Math.floor(y[n] / reach)
    for (let n = 0; n < count; n++) {
      const key = cell(n)
      cells.has(key) ? cells.get(key)!.push(n) : cells.set(key, [n])
    }
    for (let n = 0; n < count; n++) {
      const key = cell(n)
      for (let i = -1; i <= 1; i++)
        for (let j = -1; j <= 1; j++)
          for (const m of cells.get(key + i * 100_003 + j) ?? []) {
            if (m <= n) continue
            const [ax, ay] = [x[n] - x[m] || 0.1, y[n] - y[m] || 0.1]
            const far = ax * ax + ay * ay
            if (far > reach * reach) continue
            const push = 2600 / (far + 60)
            ;(dx[n] += ax * push), (dy[n] += ay * push), (dx[m] -= ax * push), (dy[m] -= ay * push)
          }
      dx[n] -= x[n] * 0.012
      dy[n] -= y[n] * 0.012
    }
    for (const [a, b] of links) {
      const [ax, ay] = [x[b] - x[a], y[b] - y[a]]
      const far = Math.hypot(ax, ay) || 1
      const pull = ((far - 60) / far) * (0.5 / Math.sqrt(Math.min(degree[a], degree[b])))
      const share = degree[a] / (degree[a] + degree[b])
      ;(dx[a] += ax * pull * (1 - share)), (dy[a] += ay * pull * (1 - share)), (dx[b] -= ax * pull * share), (dy[b] -= ay * pull * share)
    }
    const most = 40 * (1 - round / rounds) + 1
    for (let n = 0; n < count; n++) {
      const far = Math.hypot(dx[n], dy[n]) || 1
      const step = Math.min(far, most) / far
      ;(x[n] += dx[n] * step), (y[n] += dy[n] * step)
    }
  }
}
