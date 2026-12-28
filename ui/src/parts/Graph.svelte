<script lang="ts" module>
  export type Dot = {
    id: string
    w: number
    h: number
    title: string
    sub?: string
    /** A state of lib/heat.ts: it gives the colour and the shape. */
    state: string
    /** Its title is one of the first to be shown from far away. */
    weight?: number
    group?: string
  }
  export type Line = { from: string; to: string; colour?: string; /** Not settled yet. */ dashed?: boolean; name?: string; ends?: [string, string] }
</script>

<script lang="ts">
  // Draws a graph on a canvas and lets one move in it. The nodes are drawn again only when something moved or changed.
  import { onMount, untrack } from 'svelte'
  import { look } from '../lib/heat.ts'
  import type { Asked, Laid } from '../lib/layout.ts'
  import { boxOf, eased, lasts, type Box } from '../lib/move.ts'
  import { drawn as places, route } from '../lib/route.svelte.ts'
  import { tip } from '../lib/tip.svelte.ts'
  import { picks } from '../lib/picks.svelte.ts'
  import Copy from './Copy.svelte'
  import Fresh from './Fresh.svelte'
  import Nothing from './Nothing.svelte'

  let {
    nodes,
    lines,
    kind,
    picked = '',
    lit = null,
    onpick,
    thing,
    thingOf,
    lineOf,
    round = false,
    by = '',
  }: {
    nodes: Dot[]
    lines: Line[]
    kind: Asked['kind']
    picked?: string
    /** Only these are bright; the rest steps back. */
    lit?: Set<string> | null
    /** Told which node was clicked and where it stands on the screen. */
    onpick: (id: string, from: Box | null) => void
    /** The node of a thing that the page speaks of, if it is in this graph. */
    thing: (name: string) => string | null
    /** The name of a node as a thing, empty when it is none, and how it is named to an agent. */
    thingOf: (id: string) => string
    lineOf: (id: string) => string
    /** Small round nodes, for graphs where the shape says more than the words. */
    round?: boolean
    /** What the user asked to see: when that changes the graph is laid out at once, and else not under the hand. */
    by?: string
  } = $props()

  let box: HTMLDivElement
  let canvas: HTMLCanvasElement
  let map: HTMLCanvasElement
  let laid = $state.raw<Laid | null>(null)
  let drawn: { nodes: Dot[]; lines: Line[]; kind: string } = { nodes: [], lines: [], kind: '' }
  let size = $state({ w: 0, h: 0 })
  let eye = $state.raw({ x: 0, y: 0, k: 1 })
  let hover = $state(-1)
  let theme = $state(0)

  const worker = new Worker(new URL('../lib/layout.worker.ts', import.meta.url), { type: 'module' })
  let asked = 0
  let waiting: typeof drawn | null = null
  let at = new Map<string, number>()
  let ready = false
  /** The form of the graph that is laid out, and of the one that is being laid out. */
  let stands = ''
  let form = ''
  worker.onmessage = (message: MessageEvent<{ n: number; laid: Laid }>) => {
    if (message.data.n !== asked || !waiting) return
    const [old, same] = [standing(), drawn.kind === waiting.kind]
    const anchor = same ? old.get(picked) : undefined
    drawn = waiting
    stands = form
    laid = message.data.laid
    at = new Map(drawn.nodes.map((node, n) => [node.id, n]))
    const n = at.get(picked)
    // What one looks at stays where it is when the graph around it changes; each node goes from its old place to its
    // new one, and new ones grow out of the node that was opened.
    const [mx, my] = anchor && n !== undefined ? [laid.x[n] - anchor.x, laid.y[n] - anchor.y] : [0, 0]
    if (mx || my) [eye, goal, start] = [eye, goal, start].map((one) => ({ ...one, x: one.x + mx, y: one.y + my }))
    if (same && old.size) {
      from = drawn.nodes.map((node, m) => {
        const was = old.get(node.id)
        if (was) return { x: was.x + mx, y: was.y + my, k: 1 }
        const root = n ?? m
        return { x: laid!.x[root], y: laid!.y[root], k: 0 }
      })
      nodesSince = performance.now()
      run()
    } else {
      from = null
      const kept = route.sight('eye') as typeof eye | undefined
      if (kept) eye = goal = kept
      else if (n !== undefined) show(picked, 0.9, false)
      else fit(false)
    }
    ready = true
  }

  // One clock for all that moves in the picture: the nodes from their old places, and the eye to where it is led.
  let from: { x: number; y: number; k: number }[] | null = null
  let goal = { x: 0, y: 0, k: 1 }
  let start = { x: 0, y: 0, k: 1 }
  let [nodesSince, eyeSince, clock] = [0, 0, 0]
  let t = $state(1)
  function run() {
    if (clock) return
    const tick = () => {
      const long = lasts('travel')
      const share = (since: number) => (since && long ? Math.min(1, (performance.now() - since) / long) : 1)
      const [a, b] = [share(nodesSince), share(eyeSince)]
      t = eased(a)
      if (eyeSince) {
        const e = eased(b)
        // The size goes evenly from step to step, and the middle of the picture goes in a line.
        const k = start.k * (goal.k / start.k) ** e
        const mid = (one: typeof eye) => [one.x + size.w / one.k / 2, one.y + size.h / one.k / 2]
        const [[ax, ay], [bx, by]] = [mid(start), mid(goal)]
        eye = b === 1 ? goal : { k, x: ax + (bx - ax) * e - size.w / k / 2, y: ay + (by - ay) * e - size.h / k / 2 }
      }
      if (a === 1) (from = null), (nodesSince = 0)
      if (b === 1) eyeSince = 0
      clock = a < 1 || b < 1 ? requestAnimationFrame(tick) : 0
      if (!clock) route.sight('eye', eye)
    }
    tick()
  }
  function lead(to: typeof eye, moving = true) {
    goal = to
    if (!moving || !lasts('travel')) return void ((eye = to), (eyeSince = 0), route.sight('eye', to))
    start = eye
    eyeSince = performance.now()
    run()
  }
  /** The eye follows the hand at once; what led it before ends. */
  function hand(to: typeof eye) {
    eyeSince = 0
    eye = goal = to
    route.sight('eye', to)
  }
  const spot = (n: number) => {
    const f = from?.[n]
    return f ? { x: f.x + (laid!.x[n] - f.x) * t, y: f.y + (laid!.y[n] - f.y) * t, k: f.k + (1 - f.k) * t } : { x: laid!.x[n], y: laid!.y[n], k: 1 }
  }
  function standing() {
    return new Map(laid ? drawn.nodes.map((node, n) => [node.id, spot(n)] as const) : [])
  }
  let asking = ''
  let inside = false
  let changed = $state.raw<{ graph: typeof drawn; form: string } | null>(null)
  let news = $state(0)
  function layOut(graph: typeof drawn, own: string) {
    changed = null
    form = own
    waiting = graph
    const plain = graph.nodes.map(({ id, w, h, group }) => ({ id, w, h, group }))
    const gap = graph.lines.some((line) => line.name) ? 190 : undefined
    worker.postMessage({ n: ++asked, kind: graph.kind, gap, nodes: plain, edges: graph.lines.map(({ from, to }) => ({ from, to })) })
  }
  $effect(() => {
    const graph = { nodes, lines, kind }
    const own = `${kind} ${nodes.map((node) => `${node.id}:${node.w}`).join()} ${lines.map((line) => `${line.from}>${line.to}`).join()}`
    const wanted = by
    untrack(() => {
      const same = wanted === asking
      asking = wanted
      if (own === form) {
        // The same graph with other states or words: they change where they stand.
        if (stands === own) drawn = graph
        else waiting = graph
        changed = null
        news++
      } else if (same && inside && laid) changed = { graph, form: own }
      else layOut(graph, own)
    })
  })
  const take = () => changed && layOut(changed.graph, changed.form)

  export function fit(moving = true) {
    if (!laid || !size.w) return
    const k = Math.min(1.15, (size.w - 60) / Math.max(1, laid.width), (size.h - 60) / Math.max(1, laid.height))
    lead({ k, x: (laid.width - size.w / k) / 2, y: (laid.height - size.h / k) / 2 }, moving)
  }
  export function show(id: string, k = Math.max(eye.k, 0.8), moving = true) {
    const n = at.get(id)
    if (!laid || n === undefined) return
    const node = drawn.nodes[n]
    lead({ k, x: laid.x[n] + node.w / 2 - size.w / k / 2, y: laid.y[n] + node.h / 2 - size.h / k / 2 }, moving)
  }
  function boxAt(n: number): Box {
    const [area, node, { x, y }] = [boxOf(canvas), drawn.nodes[n], spot(n)]
    return { x: area.x + (x - eye.x) * eye.k, y: area.y + (y - eye.y) * eye.k, w: node.w * eye.k, h: node.h * eye.k }
  }
  // A node that was chosen and cannot be seen well is travelled to; one that is in sight stays where it is.
  $effect(() => {
    const id = picked
    untrack(() => {
      const n = at.get(id)
      if (!ready || n === undefined) return
      const [box, area] = [boxAt(n), boxOf(canvas)]
      const inside = box.x > area.x + 20 && box.y > area.y + 20 && box.x + box.w < area.x + area.w - 20 && box.y + box.h < area.y + area.h - 20
      if (eye.k <= 0.45 || !inside) show(id)
    })
  })

  onMount(() => {
    const watch = new ResizeObserver(() => {
      const first = !size.w
      size = { w: box.clientWidth, h: box.clientHeight }
      if (first && laid) fit(false)
    })
    watch.observe(box)
    const themes = new MutationObserver(() => theme++)
    themes.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
    document.fonts.ready.then(() => theme++)
    const tell = (name: string) => {
      const n = at.get(thing(name) ?? '')
      return n === undefined || !laid ? null : boxAt(n)
    }
    places.add(tell)
    return () => (watch.disconnect(), themes.disconnect(), worker.terminate(), places.delete(tell), cancelAnimationFrame(clock))
  })

  let frame = 0
  $effect(() => {
    void [laid, news, size.w, size.h, eye, t, hover, theme, picked, lit, picks.has]
    untrack(() => (frame ||= requestAnimationFrame(draw)))
  })

  const cuts = new Map<string, string>()
  function cut(c: CanvasRenderingContext2D, text: string, width: number) {
    const key = `${c.font}|${width}|${text}`
    let short = cuts.get(key)
    if (short === undefined) {
      short = text
      if (c.measureText(text).width > width) {
        let [low, high] = [0, text.length]
        while (low < high) {
          const half = (low + high + 1) >> 1
          c.measureText(`${text.slice(0, half)}…`).width <= width ? (low = half) : (high = half - 1)
        }
        short = `${text.slice(0, low)}…`
      }
      if (cuts.size > 20_000) cuts.clear()
      cuts.set(key, short)
    }
    return short
  }

  function draw() {
    frame = 0
    const began = performance.now()
    const c = canvas?.getContext('2d')
    if (!c || !laid) return
    const dense = Math.min(devicePixelRatio || 1, 2)
    if (canvas.width !== Math.round(size.w * dense) || canvas.height !== Math.round(size.h * dense)) {
      canvas.width = Math.round(size.w * dense)
      canvas.height = Math.round(size.h * dense)
    }
    const style = getComputedStyle(document.documentElement)
    const colours = new Map<string, string>()
    const colour = (name: string) => {
      if (!colours.has(name)) colours.set(name, style.getPropertyValue(`--${name}`).trim() || name)
      return colours.get(name)!
    }
    const { k } = eye
    c.setTransform(1, 0, 0, 1, 0, 0)
    c.clearRect(0, 0, canvas.width, canvas.height)
    c.setTransform(dense * k, 0, 0, dense * k, -eye.x * dense * k, -eye.y * dense * k)
    const [left, top, right, bottom] = [eye.x, eye.y, eye.x + size.w / k, eye.y + size.h / k]
    // While nodes travel their links go straight to them; the bends come back when they have arrived.
    const spots = from && drawn.nodes.map((_, n) => spot(n))
    const ways = laid.ways
    const [x, y] = spots ? [spots.map((spot) => spot.x), spots.map((spot) => spot.y)] : [laid.x, laid.y]

    // Links, gathered by their look so that each look is one stroke.
    const strokes = new Map<string, { path: Path2D; colour: string; dashed: boolean; bright: boolean }>()
    const names: { line: Line; ax: number; ay: number; bx: number; by: number }[] = []
    drawn.lines.forEach((line, e) => {
      const [a, b] = [at.get(line.from), at.get(line.to)]
      if (a === undefined || b === undefined) return
      const [from, to] = [drawn.nodes[a], drawn.nodes[b]]
      const forward = x[a] + from.w <= x[b]
      const [ax, ay] = round ? [x[a] + from.w / 2, y[a] + from.h / 2] : [forward ? x[a] + from.w : x[a], y[a] + from.h / 2]
      const [bx, by] = round ? [x[b] + to.w / 2, y[b] + to.h / 2] : [forward ? x[b] : x[b] + to.w, y[b] + to.h / 2]
      if (Math.max(ax, bx) < left - 200 || Math.min(ax, bx) > right + 200) return
      const way = spots ? null : ways[e]
      if (!way && (Math.max(ay, by) < top - 40 || Math.min(ay, by) > bottom + 40)) return
      const own = line.from === picked || line.to === picked
      const bright = lit ? lit.has(line.from) && lit.has(line.to) : own
      const key = `${line.colour ?? ''}|${line.dashed ?? ''}|${bright}`
      if (!strokes.has(key)) strokes.set(key, { path: new Path2D(), colour: line.colour ?? 'line-strong', dashed: !!line.dashed, bright })
      const { path } = strokes.get(key)!
      path.moveTo(ax, ay)
      if (round) path.lineTo(bx, by)
      else {
        let [px, py] = [ax, ay]
        const step = (qx: number, qy: number) => {
          const bend = Math.max(18, Math.abs(qx - px) / 2) * (qx >= px ? 1 : -1)
          path.bezierCurveTo(px + bend, py, qx - bend, qy, qx, qy)
          ;[px, py] = [qx, qy]
        }
        for (let i = 0; way && i < way.length; i += 2) step(way[i], way[i + 1])
        step(bx, by)
      }
      if (line.name && k > 0.55) names.push({ line, ax, ay, bx, by })
    })
    for (const { path, colour: name, dashed, bright } of strokes.values()) {
      // Many links seen at once are a texture, not lines to follow.
      c.globalAlpha = bright ? 1 : lit ? 0.14 : round && drawn.lines.length > 600 ? Math.min(1, 0.25 + k * 0.5) : 1
      c.strokeStyle = colour(bright ? 'ember' : name)
      c.lineWidth = (bright ? 1.8 : 1.2) / Math.min(1, Math.max(k, 0.3))
      // Far out dashes would only be noise.
      c.setLineDash(dashed && k > 0.4 ? [5, 5] : [])
      c.stroke(path)
    }
    c.setLineDash([])
    c.globalAlpha = 1

    const words = k > 0.45
    const far: { node: Dot; n: number; rank: number }[] = []
    c.textBaseline = 'middle'
    drawn.nodes.forEach((node, n) => {
      const [nx, ny] = [x[n], y[n]]
      if (nx > right || ny > bottom || nx + node.w < left || ny + node.h < top) return
      const faint = lit && !lit.has(node.id)
      const own = node.id === picked
      const chosen = picks.has.has(thingOf(node.id))
      const { shape, colour: name } = look(own && round ? 'chosen' : node.state)
      const tint = colour(name)
      c.globalAlpha = (faint ? 0.22 : 1) * (spots?.[n].k ?? 1)
      if (round || !words) {
        // From far away a thing is its shape alone; the titles that matter most follow below.
        const [cx, cy] = [nx + node.w / 2, ny + node.h / 2]
        c.beginPath()
        if (round) c.arc(cx, cy, node.w / 2, 0, 7)
        else c.roundRect(nx, ny, node.w, node.h, 9)
        if (shape === 'ring' || shape === 'dashed') {
          c.fillStyle = colour(round ? 'ash' : 'raised')
          c.fill()
          c.strokeStyle = tint
          c.lineWidth = Math.min(4, 1.3 / k)
          if (!round) c.stroke()
        } else {
          c.fillStyle = tint
          if (shape === 'live' && !faint) {
            c.globalAlpha = 0.24
            c.lineWidth = 9 / Math.max(k, 0.2)
            c.strokeStyle = tint
            c.stroke()
            c.globalAlpha = 1
          }
          c.fill()
        }
        if (chosen) {
          c.strokeStyle = colour('ember')
          c.lineWidth = Math.min(8, 2 / k)
          c.stroke()
        }
        if (!faint) far.push({ node, n, rank: own ? 1e9 : n === hover ? 1e8 : (shape === 'live' ? 1e6 : 0) + (node.weight ?? 0) })
        return
      }
      c.beginPath()
      c.roundRect(nx, ny, node.w, node.h, 10)
      c.fillStyle = colour(n === hover ? 'raised' : 'card')
      c.fill()
      c.lineWidth = own || chosen ? 1.8 : 1
      c.strokeStyle = own || chosen || shape === 'live' ? colour('ember') : colour('line-strong')
      c.stroke()
      glyph(c, shape, tint, nx + 15, ny + (node.sub === undefined ? node.h / 2 : 15))
      if (node.sub !== undefined) {
        c.font = '11px "Commit Mono"'
        c.fillStyle = colour('ink-3')
        c.fillText(cut(c, node.sub, node.w - 40), nx + 28, ny + 15)
      }
      c.font = '500 13px "Hanken Grotesk Variable"'
      c.fillStyle = colour(shape === 'dot' || shape === 'bar' ? 'ink-2' : 'ink')
      const inset = node.sub === undefined ? 28 : 11
      c.fillText(cut(c, node.title, node.w - inset - 10), nx + inset, node.sub === undefined ? ny + node.h / 2 : ny + 33)
    })
    c.globalAlpha = 1
    // The joints where lines meet a node.
    if (k > 0.4 && !round) {
      const joints = new Path2D()
      const hot = new Path2D()
      for (const line of drawn.lines) {
        const [a, b] = [at.get(line.from), at.get(line.to)]
        if (a === undefined || b === undefined) continue
        const [from, to] = [drawn.nodes[a], drawn.nodes[b]]
        const forward = x[a] + from.w <= x[b]
        const into = lit ? (lit.has(line.from) && lit.has(line.to) ? hot : null) : line.from === picked || line.to === picked ? hot : joints
        for (const [n, node, right] of [[a, from, forward], [b, to, !forward]] as const) {
          const [jx, jy] = [x[n] + (right ? node.w : 0), y[n] + node.h / 2]
          into?.moveTo(jx + 3, jy)
          into?.arc(jx, jy, 3, 0, 7)
        }
      }
      c.fillStyle = colour('ink-3')
      c.fill(joints)
      c.fillStyle = colour('ember')
      c.fill(hot)
    }
    titles(c, far, colour)
    c.globalAlpha = 1
    c.textAlign = 'center'
    const ends = new Map<string, number>()
    const counts = new Map<string, Set<string>>()
    for (const { from, to, ends: own } of drawn.lines)
      for (const [n, id] of [from, to].entries()) {
        ends.set(id, (ends.get(id) ?? 0) + 1)
        if (own) (counts.get(id + n) ?? counts.set(id + n, new Set()).get(id + n)!).add(own[n])
      }
    for (const { line, ax, ay, bx, by } of names) {
      if (lit && !(lit.has(line.from) && lit.has(line.to))) continue
      const tag = (text: string, tx: number, ty: number, strong: boolean, side = 0) => {
        c.font = strong ? '600 11px "Commit Mono"' : '500 11px "Hanken Grotesk Variable"'
        const width = c.measureText(text).width + 9
        const middle = tx + (side * width) / 2
        c.fillStyle = colour('well')
        c.beginPath()
        c.roundRect(middle - width / 2, ty - 8, width, 16, 8)
        c.fill()
        c.fillStyle = colour(strong ? 'ink' : 'ink-2')
        c.fillText(text, middle, ty + 0.5)
      }
      // The name stands at the end where fewer links meet, so that a bundle of them stays readable.
      const [atFrom, way] = [ends.get(line.from)! <= ends.get(line.to)!, Math.sign(bx - ax || 1)]
      const [fromCount, toCount] = line.ends ?? ['', '']
      // Where links meet that have different counts at that end, each says its own beside its name.
      const alike = counts.get(atFrom ? `${line.to}1` : `${line.from}0`)?.size === 1
      if (alike) tag(atFrom ? toCount : fromCount, atFrom ? bx - way * 15 : ax + way * 15, atFrom ? by : ay, true)
      const [sx, sy, side] = atFrom ? [ax + way * 8, ay, way] : [bx - way * 8, by, -way]
      const own = atFrom ? fromCount : toCount
      if (own !== '') tag(own, sx + side * 7, sy, true)
      const far = atFrom ? toCount : fromCount
      const next = sx + (own === '' ? 0 : side * (14 + 7 * own.length))
      tag(line.name!, next, sy, false, side)
      if (!alike && far !== '') tag(far, next + side * c.measureText(line.name!).width, sy, true, side)
    }
    c.textAlign = 'start'
    drawMap(colour)
    performance.measure('graph', { start: began })
  }

  function glyph(c: CanvasRenderingContext2D, shape: string, tint: string, gx: number, gy: number) {
    c.strokeStyle = c.fillStyle = tint
    c.lineWidth = 1.6
    c.beginPath()
    if (shape === 'bar') c.moveTo(gx - 3.5, gy), c.lineTo(gx + 3.5, gy)
    else if (shape === 'cross') c.moveTo(gx - 3, gy - 3), c.lineTo(gx + 3, gy + 3), c.moveTo(gx + 3, gy - 3), c.lineTo(gx - 3, gy + 3)
    else c.arc(gx, gy, 3.4, 0, 7)
    if (shape === 'dot') return c.fill()
    if (shape === 'live') {
      c.fill()
      const strength = c.globalAlpha
      c.globalAlpha = strength * 0.26
      c.beginPath()
      c.arc(gx, gy, 6.4, 0, 7)
      c.fill()
      c.globalAlpha = strength
      return
    }
    c.setLineDash(shape === 'dashed' ? [2, 2] : [])
    c.stroke()
    c.setLineDash([])
    if (shape === 'half') c.beginPath(), c.arc(gx, gy, 3.4, -Math.PI / 2, Math.PI / 2), c.fill()
  }

  /** Titles at a size that can be read, the weightiest first, as many as fit without covering each other. */
  function titles(c: CanvasRenderingContext2D, far: { node: Dot; n: number; rank: number }[], colour: (name: string) => string) {
    if (!laid || !far.length) return
    const { k } = eye
    c.save()
    c.setTransform(canvas.width / size.w, 0, 0, canvas.height / size.h, 0, 0)
    c.font = '500 12px "Hanken Grotesk Variable"'
    const taken: [number, number, number, number][] = []
    for (const { node, n } of far.sort((a, b) => b.rank - a.rank).slice(0, 260)) {
      const [sx, sy] = [(laid.x[n] + node.w - eye.x) * k + 5, (laid.y[n] + node.h / 2 - eye.y) * k]
      const text = cut(c, node.title, 170)
      const width = c.measureText(text).width
      if (taken.some(([a, b, right, bottom]) => sx < right && sx + width > a && sy - 9 < bottom && sy + 9 > b)) continue
      taken.push([sx - 4, sy - 9, sx + width + 8, sy + 9])
      c.lineWidth = 4
      c.lineJoin = 'round'
      c.strokeStyle = colour('well')
      c.strokeText(text, sx, sy)
      c.fillStyle = colour(node.id === picked ? 'ink' : 'ink-2')
      c.fillText(text, sx, sy)
      if (taken.length >= 60) break
    }
    c.restore()
  }

  let mapOf: Laid | null = null
  let mapPicture: HTMLCanvasElement | null = null
  let mapTheme = -1
  function drawMap(colour: (name: string) => string) {
    const c = map?.getContext('2d')
    if (!c || !laid) return
    const [w, h] = [map.width, map.height]
    const s = Math.min(w / laid.width, h / laid.height)
    const [ox, oy] = [(w - laid.width * s) / 2, (h - laid.height * s) / 2]
    if (mapOf !== laid || mapTheme !== theme) {
      mapPicture = Object.assign(document.createElement('canvas'), { width: w, height: h })
      const m = mapPicture.getContext('2d')!
      drawn.nodes.forEach((node, n) => {
        const { shape, colour: name } = look(node.state)
        m.fillStyle = colour(shape === 'ring' ? 'ash' : name)
        m.globalAlpha = shape === 'live' ? 1 : 0.6
        m.fillRect(ox + laid!.x[n] * s, oy + laid!.y[n] * s, Math.max(1.4, node.w * s), Math.max(1.4, node.h * s))
      })
      mapOf = laid
      mapTheme = theme
    }
    c.clearRect(0, 0, w, h)
    c.drawImage(mapPicture!, 0, 0)
    if (whole) return
    const inside = (value: number, most: number) => Math.max(1, Math.min(most - 1, value))
    const [fx, fy] = [inside(ox + eye.x * s, w), inside(oy + eye.y * s, h)]
    const [tx, ty] = [inside(ox + (eye.x + size.w / eye.k) * s, w), inside(oy + (eye.y + size.h / eye.k) * s, h)]
    c.strokeStyle = colour('ink-2')
    c.lineWidth = 2
    c.beginPath()
    c.roundRect(fx, fy, tx - fx, ty - fy, 6)
    c.stroke()
  }
  function byMap(event: PointerEvent) {
    if (!laid || !(event.buttons & 1)) return
    map.setPointerCapture(event.pointerId)
    const area = map.getBoundingClientRect()
    const s = Math.min(map.width / laid.width, map.height / laid.height)
    const px = (((event.clientX - area.left) / area.width) * map.width - (map.width - laid.width * s) / 2) / s
    const py = (((event.clientY - area.top) / area.height) * map.height - (map.height - laid.height * s) / 2) / s
    hand({ ...eye, x: px - size.w / eye.k / 2, y: py - size.h / eye.k / 2 })
  }

  function hit(event: MouseEvent) {
    if (!laid) return -1
    const area = canvas.getBoundingClientRect()
    const [px, py] = [(event.clientX - area.left) / eye.k + eye.x, (event.clientY - area.top) / eye.k + eye.y]
    const slack = round ? 5 / eye.k : 0
    for (let n = drawn.nodes.length - 1; n >= 0; n--) {
      const [node, { x, y }] = [drawn.nodes[n], spot(n)]
      if (px >= x - slack && py >= y - slack && px <= x + node.w + slack && py <= y + node.h + slack) return n
    }
    return -1
  }

  /** Where all is in sight, no map is needed. */
  const whole = $derived(!!laid && eye.x <= 0 && eye.y <= 0 && eye.x + size.w / eye.k >= laid.width && eye.y + size.h / eye.k >= laid.height)
  // The copy glyph stands at the right end of the node under the pointer, or of the chosen one.
  const marked = $derived.by(() => {
    void [eye, laid, t]
    if (!laid || eye.k < 0.3) return null
    const n = hover >= 0 ? hover : (at.get(picked) ?? -1)
    if (n < 0 || !drawn.nodes[n] || !thingOf(drawn.nodes[n].id)) return null
    const [node, { x, y }] = [drawn.nodes[n], spot(n)]
    return { id: node.id, x: (x + node.w - eye.x) * eye.k, y: (y - eye.y) * eye.k }
  })

  // The node under the pointer says its whole title.
  $effect(() => {
    if (hover < 0 || !drawn.nodes[hover]) return
    const node = drawn.nodes[hover]
    untrack(() => tip.show([node.sub, node.title].filter(Boolean).join('\n'), boxAt(hover)))
    return tip.gone
  })

  let grip: { x: number; y: number; moved: boolean } | null = null
  function down(event: PointerEvent) {
    grip = { x: event.clientX, y: event.clientY, moved: false }
    canvas.setPointerCapture(event.pointerId)
  }
  function move(event: PointerEvent) {
    if (!grip) return void (hover = hit(event))
    const [dx, dy] = [event.clientX - grip.x, event.clientY - grip.y]
    if (!grip.moved && Math.hypot(dx, dy) < 4) return
    grip = { x: event.clientX, y: event.clientY, moved: true }
    hand({ ...eye, x: eye.x - dx / eye.k, y: eye.y - dy / eye.k })
  }
  function up(event: PointerEvent) {
    if (grip && !grip.moved) {
      const n = hit(event)
      if (n >= 0 && (event.ctrlKey || event.metaKey || event.shiftKey)) picks.turn({ thing: thingOf(drawn.nodes[n].id), line: () => lineOf(drawn.nodes[n].id) })
      else onpick(n < 0 ? '' : drawn.nodes[n].id, n < 0 ? null : boxAt(n))
    }
    grip = null
  }
  /** By a button the picture travels, by the wheel it follows the hand. */
  function zoom(by: number, px = size.w / 2, py = size.h / 2, moving = true) {
    const base = moving ? goal : eye
    const k = Math.min(2.5, Math.max(0.03, base.k * by))
    const next = { k, x: base.x + px / base.k - px / k, y: base.y + py / base.k - py / k }
    if (moving) lead(next)
    else hand(next)
  }
  function wheel(event: WheelEvent) {
    event.preventDefault()
    const area = canvas.getBoundingClientRect()
    zoom(Math.exp(-event.deltaY * (event.deltaMode ? 0.05 : 0.0016)), event.clientX - area.left, event.clientY - area.top, false)
  }
  function key(event: KeyboardEvent) {
    const step = 140 / goal.k
    const ways: Record<string, () => void> = {
      ArrowLeft: () => lead({ ...goal, x: goal.x - step }),
      ArrowRight: () => lead({ ...goal, x: goal.x + step }),
      ArrowUp: () => lead({ ...goal, y: goal.y - step }),
      ArrowDown: () => lead({ ...goal, y: goal.y + step }),
      '+': () => zoom(1.25),
      '=': () => zoom(1.25),
      '-': () => zoom(0.8),
      '0': () => fit(),
    }
    if (event.ctrlKey || event.metaKey || !ways[event.key]) return
    event.preventDefault()
    event.stopPropagation()
    ways[event.key]()
  }
</script>

<div class="graph" bind:this={box} role="presentation" onpointerenter={() => (inside = true)} onpointerleave={() => ((inside = false), take())}>
  <div class="fresh"><Fresh n={changed ? 1 : 0} word="change, take it in" {take} /></div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <!-- A picture that is driven by keys and pointer is an application to a screen reader. -->
  <!-- svelte-ignore a11y_no_interactive_element_to_noninteractive_role -->
  <canvas
    bind:this={canvas}
    class={{ over: hover >= 0 }}
    tabindex="0"
    role="application"
    aria-label="Graph of {nodes.length} things and {lines.length} links. Arrow keys move, plus and minus zoom, 0 shows all."
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointerleave={(event) => (event.relatedTarget as Element | null)?.closest?.('.mark') || (hover = -1)}
    onwheel={wheel}
    onkeydown={key}
  ></canvas>
  {#if marked}<div class="mark" style:transform="translate({marked.x}px, {marked.y}px)"><Copy line={() => lineOf(marked!.id)} /></div>{/if}
  <div class="tools">
    <button class="pill tight solid" onclick={() => zoom(0.8)} aria-label="Zoom out">−</button>
    <button class="pill tight solid" onclick={() => fit()}>Show all</button>
    <button class="pill tight solid" onclick={() => zoom(1.25)} aria-label="Zoom in">+</button>
  </div>
  <canvas class="map" style:visibility={whole ? 'hidden' : undefined} bind:this={map} width="400" height="240" onpointerdown={byMap} onpointermove={byMap} aria-hidden="true"></canvas>
  {#if !laid && nodes.length}<div class="wait"><Nothing kind="loading" says="Laying out {nodes.length} nodes" /></div>{/if}
</div>

<style>
  .graph {
    position: relative;
    overflow: hidden;
    height: 100%;
    min-height: 0;
    border-radius: inherit;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    cursor: grab;
    touch-action: none;
  }
  canvas:active {
    cursor: grabbing;
  }
  .over {
    cursor: pointer;
  }
  .map {
    inset: auto 14px 14px auto;
    width: 200px;
    height: 120px;
    border: 1px solid var(--line);
    border-radius: var(--radius-in);
    background: var(--card);
    cursor: crosshair;
  }
  .fresh {
    position: absolute;
    z-index: 3;
    top: 8px;
    left: 0;
    right: 0;
    height: 0;
  }
  .mark {
    position: absolute;
    top: 2px;
    left: -34px;
    border-radius: 8px;
    background: var(--raised);
  }
  .tools {
    position: absolute;
    left: 14px;
    bottom: 14px;
    display: flex;
    gap: 6px;
  }
  .solid {
    background: var(--card);
  }
  .wait {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
</style>
