<script lang="ts" module>
  /** What a graph showed that has just given its place to another one: that begins with it, and is never blank while it is
      still being laid out. */
  let last: { canvas: HTMLCanvasElement; map: HTMLCanvasElement | null } | null = null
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
    /** Its number in a row that is shown, as the longest chain. */
    step?: number
    /** Its title broken into lines, when the node is made for it. */
    lines?: string[]
  }
  export type Line = { from: string; to: string; colour?: string; /** Not settled yet. */ dashed?: boolean; /** Between an epic and its work, outside the dependencies. */ epic?: boolean; name?: string; /** Its name is read from `to` to `from`. */ back?: boolean; ends?: [string, string] }
</script>

<script lang="ts">
  // Draws a graph on a canvas and lets one move in it. The nodes are drawn again only when something moved or changed.
  import { onMount, untrack } from 'svelte'
  import { around, frame, free, hasMap, sees } from '../lib/frame.ts'
  import { look } from '../lib/heat.ts'
  import { paths } from './Icon.svelte'
  import { across, LETTERS } from '../lib/cards.ts'
  import type { Asked, Laid } from '../lib/layout.ts'
  import { boxOf, eased, lasts, type Box } from '../lib/move.ts'
  import { many } from '../lib/words.ts'
  import { intoPanel, keeps } from '../lib/route.svelte.ts'
  import { tip, TOUCH } from '../lib/tip.svelte.ts'
  import { picks } from '../lib/picks.svelte.ts'
  import { touch } from '../lib/phone.ts'
  import Again from './Again.svelte'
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
    thingOf,
    lineOf,
    round = false,
    rootLast = false,
    by = '',
    near = null,
    under: sheet = 0,
  }: {
    nodes: Dot[]
    lines: Line[]
    kind: Asked['kind']
    picked?: string
    /** Only these are bright; the rest steps back. */
    lit?: Set<string> | null
    /** Told which node was clicked and where it stands on the screen. */
    onpick: (id: string) => void
    /** The name of a node as a thing, empty when it is none, and how it is named to an agent. */
    thingOf: (id: string) => string
    lineOf: (id: string) => string
    /** Small round nodes, for graphs where the shape says more than the words. */
    round?: boolean
    rootLast?: boolean
    /** What the user asked to see: when that changes the graph is laid out at once, and else not under the hand. */
    by?: string
    /** On a phone: the node at which one begins, near enough to read, since all at once would be dust. What comes first
        stands above then. */
    near?: string | null
    /** So much of the picture is covered from below. */
    under?: number
  } = $props()

  const upright = $derived(near !== null)
  /** Below the picture on a phone: how much there is, and the button that shows all of it. */
  let foot = $state(0)
  const covered = $derived(Math.max(0, sheet - foot))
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
  let form = { content: '', dimensions: '' }
  let stands = form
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
      // What was brought into view stays in view, as long as it can be read as well as before.
      if (restored()) return
      if (afresh) return ((afresh = false), begin())
      if (aim) {
        const to = aimed(aim)
        if (to && (to.k >= WORDS || eye.k < WORDS)) lead(to)
      }
    } else {
      from = null
      if (!restored(false)) begin(false)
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
    }
    tick()
  }
  function lead(to: typeof eye, moving = true) {
    goal = to
    if (!moving || !lasts('travel')) return void ((eye = to), (eyeSince = 0))
    start = eye
    eyeSince = performance.now()
    run()
  }
  /** The eye follows the hand at once; what led it before ends. */
  function hand(to: typeof eye) {
    aim = restore = null
    afresh = false
    eyeSince = 0
    eye = goal = to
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
  let changed = $state.raw<{ graph: typeof drawn; form: typeof form } | null>(null)
  let news = $state(0)
  const height = $derived(kind === 'order' && !upright ? size.h : undefined)
  function layOut(graph: typeof drawn, own: typeof form) {
    changed = null
    form = own
    waiting = graph
    const plain = graph.nodes.map(({ id, w, h, group }) => ({ id, w, h, group }))
    const gap = graph.lines.some((line) => line.name) ? 190 : undefined
    worker.postMessage({ n: ++asked, kind: graph.kind, gap, height, rootLast, across: upright ? across() : undefined, nodes: plain, edges: graph.lines.map(({ from, to, name }) => ({ from, to, name })) })
  }
  $effect(() => {
    const graph = { nodes, lines, kind }
    if (height === 0) return
    // A different amount of room calls for a layout, but only different nodes or links are news.
    const own = {
      content: `${kind} ${nodes.map(node => node.id).join()} ${lines.map(line => `${line.from}>${line.to}`).join()}`,
      dimensions: `${upright ? across() : height ?? ''} ${nodes.map(node => upright ? `${node.w}:${node.h}` : node.w).join()}`,
    }
    const wanted = by
    untrack(() => {
      const same = wanted === asking
      asking = wanted
      const sameContent = own.content === form.content
      if (sameContent && own.dimensions === form.dimensions) {
        // The same graph with other states or words: they change where they stand.
        if (stands === form) drawn = graph
        else waiting = graph
        changed = null
        news++
      } else if (!sameContent && same && inside && laid) changed = { graph, form: own }
      else layOut(graph, own)
    })
  })
  const take = () => changed && layOut(changed.graph, changed.form)

  /** Where one looks: how near, and how far the middle of the picture is from the node next to it. So the same is seen
      again when the graph has grown or the room has another size. */
  type Seen = { k: number; id: string; dx: number; dy: number; aim: typeof aim }
  /** What the way back brings again. It holds until the hand moves the picture, since nodes may still be on their way. */
  let restore: Seen | null = null
  /** The next layout is looked at as if one had just come in. */
  let afresh = false
  const middle = (n: number) => [laid!.x[n] + drawn.nodes[n].w / 2, laid!.y[n] + drawn.nodes[n].h / 2]
  function seen(): Seen | undefined {
    if (restore) return restore
    if (!laid || !size.w || !drawn.nodes.length) return
    const [x, y] = [goal.x + size.w / goal.k / 2, goal.y + size.h / goal.k / 2]
    let [best, least] = [0, Infinity]
    drawn.nodes.forEach((_, n) => {
      const [cx, cy] = middle(n)
      const far = Math.hypot(cx - x, cy - y)
      if (far < least) (best = n), (least = far)
    })
    const [cx, cy] = middle(best)
    return { k: goal.k, id: drawn.nodes[best].id, dx: x - cx, dy: y - cy, aim }
  }
  function restored(moving = true) {
    const n = restore ? at.get(restore.id) : undefined
    if (!restore || n === undefined || !size.w) return false
    const { k, dx, dy } = restore
    const [cx, cy] = middle(n)
    aim = restore.aim
    lead({ k, x: cx + dx - size.w / k / 2, y: cy + dy - size.h / k / 2 }, moving)
    return true
  }
  /** As one sees it on coming in: all of it, or what is chosen when all would be too small to read. */
  function begin(moving = true) {
    const first = at.has(picked) ? picked : near
    if (upright && first !== null && at.has(first)) return bring([first], moving)
    if (at.has(picked) && (aimed('all')?.k ?? 1) < WORDS) bring(beside(picked), moving)
    else bring('all', moving)
  }
  $effect(() => untrack(() => keeps(rootLast ? 'eye-last' : 'eye', {
    save: seen,
    load(value) {
      restore = (value as Seen | undefined) ?? null
      if (ready && restore) restored()
      else if (ready) begin()
      afresh = !restore
    },
    // From here one goes on: what was brought back is now the place one is in.
    leave: () => ((restore = null), (afresh = false)),
  })))

  /** What was brought into view last: all, or some nodes. It is held there when the room changes, as when the panel
      opens, until the hand takes the picture. */
  let aim: 'all' | string[] | null = null
  const boxOfNode = (n: number) => ({ x: laid!.x[n], y: laid!.y[n], w: drawn.nodes[n].w, h: drawn.nodes[n].h })
  /** The eye that sees what is aimed at. */
  function aimed(what: NonNullable<typeof aim>, moving = true): typeof eye | null {
    if (!laid || !size.w) return null
    if (what === 'all') return frame({ x: 0, y: 0, w: laid.width, h: laid.height }, free(size, false), { x: SIDE, y: 24 }, 1.15)
    const boxes = what.flatMap((id) => at.get(id) ?? []).map(boxOfNode)
    if (!boxes.length) return null
    if (upright && boxes.length === 1) {
      // Near enough to read, with room after it for what waits for it.
      const [k, { x, y, w, h }] = [1, boxes[0]]
      const high = size.h - covered
      // To the side one is only taken when it stands outside.
      const aside = moving && goal.k === k && x - goal.x >= EDGE && x + w - goal.x <= size.w - EDGE
      return { k, x: aside ? goal.x : x + w / 2 - size.w / 2, y: y - Math.max(12, high * 0.3 - h / 2) }
    }
    // Beside the steps of a row there is room for their titles; one alone is only brought to where it can be read.
    const steps = what.some((id) => drawn.nodes[at.get(id) ?? -1]?.step)
    return boxes.length > 1 ? frame(around(boxes), free(size, true), steps ? { x: SIDE / 1.5, y: 84 } : { x: 20, y: 20 }, 1.15) : frame(boxes[0], free(size, true), { x: 20, y: 20 }, Math.max(goal.k, 0.8))
  }
  function bring(what: NonNullable<typeof aim>, moving = true) {
    const to = aimed(what, moving)
    aim = what
    if (to) lead(to, moving)
  }
  /** All of the picture, or all of these, as the user asks for it. */
  export const show = (what: NonNullable<typeof aim> = 'all') => {
    restore = null
    afresh = false
    bring(what)
  }
  function boxAt(n: number): Box {
    const [area, node, { x, y }] = [boxOf(canvas), drawn.nodes[n], spot(n)]
    return { x: area.x + (x - eye.x) * eye.k, y: area.y + (y - eye.y) * eye.k, w: node.w * eye.k, h: node.h * eye.k }
  }
  // A node that was chosen and cannot be seen well is travelled to; one that is in sight stays where it is.
  $effect(() => {
    const id = picked
    void covered
    untrack(() => {
      const n = at.get(id)
      if (ready && n !== undefined) keepSeen(n)
    })
  })
  /** Brings a node into view, unless it is seen well already. */
  function keepSeen(n: number) {
    // The place that one came back to, or into, is on its way and says itself where to look.
    if (restore || afresh) return
    // One that is too small to read is not seen well, whatever else is shown with it.
    if (goal.k > NEAR && sees(boxOfNode(n), goal, upright ? [{ x: 0, y: 0, w: size.w, h: size.h - covered }] : free(size, true), upright ? EDGE : undefined)) return
    bring(beside(drawn.nodes[n].id))
  }
  /** A node with all that is linked to it, when they can be read together; else the node alone. */
  function beside(id: string) {
    if (upright) return [id]
    const all = [id, ...drawn.lines.flatMap(({ from, to, epic }) => (epic ? [] : from === id ? to : to === id ? from : []))]
    return all.length > 1 && (aimed(all)?.k ?? 0) >= WORDS ? all : [id]
  }

  /** Whether the small map of the graph before stands here still. */
  let mapStays = $state(false)
  onMount(() => {
    // One that stood where there was no room has no picture to leave.
    if (last?.canvas.width && last.canvas.height) {
      const dense = Math.min(devicePixelRatio || 1, 2)
      Object.assign(canvas, { width: Math.round(box.clientWidth * dense), height: Math.round(box.clientHeight * dense) })
      canvas.getContext('2d')!.drawImage(last.canvas, 0, 0)
      if (last.map) map.getContext('2d')!.drawImage(last.map, 0, 0)
      mapStays = !!last.map
    }
    const mine = { canvas, map }
    const watch = new ResizeObserver(() => {
      const first = !size.w
      size = { w: box.clientWidth, h: box.clientHeight }
      if (!laid) return
      const n = at.get(picked)
      if (restore) restored(!first)
      else if (first) begin(false)
      // With less room, as beside the panel that has just opened, all of it could become too small to read. Then the
      // chosen one is kept in view alone.
      else if (n !== undefined && (!aim || (goal.k > NEAR && (aimed(aim)?.k ?? 1) <= NEAR))) (aim = null), keepSeen(n)
      else if (aim) bring(aim)
    })
    watch.observe(box)
    const themes = new MutationObserver(() => theme++)
    themes.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
    document.fonts.ready.then(() => theme++)
    return () => {
      const own = (last = { canvas: mine.canvas, map: mapped ? mine.map : null })
      // Only for the one that comes in the same moment.
      queueMicrotask(() => last === own && (last = null))
      watch.disconnect(), themes.disconnect(), worker.terminate(), cancelAnimationFrame(clock)
    }
  })

  const WORDS = 0.62
  /** So near one still sees well which node is which. */
  const NEAR = 0.45
  /** So near to the edge of a phone a card may stand. */
  const EDGE = 4
  /** The size of a title that is read from far away, and half of what a line of it takes. */
  const [TITLE, HALF] = touch ? [14, 9] : [12.5, 8]
  /** Room at the sides of the whole picture, for the titles of what stands at its edge: in layers that is what comes first. */
  const SIDE = $derived(Math.min(kind === 'layers' || kind === 'order' ? 212 : 130, size.w * 0.23))
  let due = 0
  $effect(() => {
    void [laid, news, size.w, size.h, eye, t, hover, theme, picked, lit, picks.has]
    untrack(() => (due ||= requestAnimationFrame(draw)))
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

  /** A text on so many lines at most, broken between words; only the last is cut, when it must be. */
  function broken(c: CanvasRenderingContext2D, text: string, width: number, most: number): string[] {
    if (most === 1 || c.measureText(text).width <= width) return [cut(c, text, width)]
    let end = 0
    for (let at = text.indexOf(' '); at > 0 && c.measureText(text.slice(0, at)).width <= width; at = text.indexOf(' ', at + 1)) end = at
    return end ? [text.slice(0, end), ...broken(c, text.slice(end + 1), width, most - 1)] : [cut(c, text, width)]
  }
  const wraps = new Map<string, { lines: string[]; width: number; whole: boolean }>()
  function wrapped(c: CanvasRenderingContext2D, text: string, width: number, most = 2) {
    const key = `${width}|${most}|${text}`
    if (!wraps.has(key)) {
      if (wraps.size > 20_000) wraps.clear()
      const lines = broken(c, text, width, most)
      wraps.set(key, { lines, width: Math.max(...lines.map((line) => c.measureText(line).width)), whole: lines.join(' ') === text })
    }
    return wraps.get(key)!
  }

  /** The box, its joints and the names on its links. */
  const nearness = (k: number) => 1 - (1 - Math.min(1, k)) ** 2
  /** From a full-size title down to half a CSS pixel. Let the words inside lose a tenth of their strength
      (about one wheel step) before the title beside them starts to appear. */
  function titleFade(px: number) {
    const t = Math.max(0, Math.min(1, (12.5 - px) / (12.5 - 0.5)))
    const fade = t * t * (3 - 2 * t)
    return { inside: 1 - fade, beside: Math.max(0, (fade - 0.1) / 0.9) }
  }
  type Said = { n: number; node: Dot; x: number; y: number; strong: number; ink: string }
  /** The words of a box as they fit in it, each line with its place. */
  type Fit = { of: string; sub: string; lines: [text: string, x: number, y: number][] }
  const fitted = new WeakMap<Dot, Fit>()
  const textSize = $derived(upright ? 14 : 12.5)
  const TEXT = $derived(`500 ${textSize}px "Hanken Grotesk Variable"`)
  const SUB = $derived(`${upright ? 14 : 11}px "Commit Mono"`)
  function fit(c: CanvasRenderingContext2D, all: Said[]) {
    // With other fonts, as when they have come, the words fit in otherwise.
    const of = `${SUB} ${TEXT} ${theme}`
    const fresh = all.filter(({ node }) => fitted.get(node)?.of !== of)
    if (!fresh.length) return
    c.font = SUB
    for (const { node } of fresh) fitted.set(node, { of, sub: node.sub === undefined ? '' : cut(c, `${node.step ? `${node.step}.  ` : ''}${node.sub}`, node.w - 40), lines: [] })
    c.font = TEXT
    for (const { node } of fresh)
      fitted.get(node)!.lines = node.lines ? node.lines.map((text, n) => [text, 11, 36 + n * 17])
        : node.sub === undefined ? [[cut(c, node.title, node.w - 38), 28, node.h / 2]]
        : node.h < 60 ? [[cut(c, node.title, node.w - 21), 11, 33]]
        : wrapped(c, node.title, node.w - 21).lines.map((text, n) => [text, 11, 32 + n * 16])
  }
  /** Pictures of the words of all boxes, at a few sizes: thousands of small letters are written once and not in each frame.
      They serve where letters are drawn at half their size or smaller, each time from the next larger picture. */
  const SIZES = [0.5, 0.25, 0.125]
  type Print = { canvas: HTMLCanvasElement; c: CanvasRenderingContext2D; w: number; h: number; across: number; cells: { fit: Fit; ink: string }[] }
  const prints = new Map<number, Print>()
  let largest = { of: null as typeof drawn | null, w: 0, h: 0 }
  function printed(scale: number, colour: (name: string) => string, all: Said[]) {
    if (largest.of !== drawn) largest = { of: drawn, w: Math.max(...drawn.nodes.map((node) => node.w)), h: Math.max(...drawn.nodes.map((node) => node.h)) }
    const [w, h] = [Math.ceil(largest.w * scale), Math.ceil(largest.h * scale)]
    const many = drawn.nodes.length
    const across = Math.ceil(Math.sqrt((many * h) / w))
    let print = prints.get(scale)
    if (!print || print.w !== w || print.h !== h || print.across !== across) {
      const canvas = Object.assign(document.createElement('canvas'), { width: across * w, height: Math.ceil(many / across) * h })
      print = { canvas, c: canvas.getContext('2d')!, w, h, across, cells: [] }
      prints.set(scale, print)
    }
    const { c, cells } = print
    const alike = (a: Fit, b: Fit) => a === b || (a.of === b.of && a.sub === b.sub && a.lines.length === b.lines.length && a.lines.every(([text], n) => text === b.lines[n][0]))
    const anew: Said[] = []
    fit(c, all)
    for (const said of all) {
      const [is, was] = [fitted.get(said.node)!, cells[said.n]]
      if (was && was.ink === said.ink && alike(was.fit, is)) continue
      cells[said.n] = { fit: is, ink: said.ink }
      const [x, y] = [(said.n % across) * w, Math.floor(said.n / across) * h]
      c.setTransform(1, 0, 0, 1, 0, 0)
      c.clearRect(x, y, w, h)
      anew.push({ ...said, x: x / scale, y: y / scale, strong: 1 })
    }
    if (anew.length) {
      c.setTransform(scale, 0, 0, scale, 0, 0)
      c.textBaseline = 'middle'
      write(c, colour, anew)
    }
    return print
  }
  /** The words of these boxes on the picture, of which a point has so many of the screen's. */
  function say(c: CanvasRenderingContext2D, colour: (name: string) => string, all: Said[], sharp: number) {
    const scale = SIZES.findLast((size) => size >= sharp)
    if (!scale) return fit(c, all), write(c, colour, all)
    const { canvas, w, h, across } = printed(scale, colour, all)
    for (const { n, x, y, strong } of all) {
      c.globalAlpha = strong
      c.drawImage(canvas, (n % across) * w, Math.floor(n / across) * h, w, h, x, y, w / scale, h / scale)
    }
  }
  /** Writes them, all that have one font together, since taking up another costs more than writing. */
  function write(c: CanvasRenderingContext2D, colour: (name: string) => string, all: Said[]) {
    c.font = TEXT
    for (const { node, x, y, strong, ink } of all) {
      c.globalAlpha = strong
      c.fillStyle = colour(ink)
      for (const [text, dx, dy] of fitted.get(node)!.lines) c.fillText(text, x + dx, y + dy)
    }
    c.font = SUB
    c.fillStyle = colour('ink-3')
    for (const { node, x, y, strong } of all) {
      const { sub } = fitted.get(node)!
      c.globalAlpha = strong
      if (sub) c.fillText(sub, x + 28, y + 15)
    }
  }
  /** What a thing is from far away: its shape and colour, on the path that stands. */
  function shaped(c: CanvasRenderingContext2D, colour: (name: string) => string, shape: string, tint: string, k: number, glows: boolean) {
    const strength = c.globalAlpha
    if (shape === 'ring' || shape === 'dashed') {
      c.fillStyle = colour(round ? 'ash' : 'raised')
      c.fill()
      c.strokeStyle = tint
      c.lineWidth = Math.min(4, 1.3 / k)
      if (!round) c.stroke()
      return
    }
    c.fillStyle = tint
    if (shape === 'live' && glows) {
      c.globalAlpha = strength * 0.24
      c.lineWidth = 9 / Math.max(k, 0.2)
      c.strokeStyle = tint
      c.stroke()
      c.globalAlpha = strength
    }
    c.fill()
  }

  function draw() {
    due = 0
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
    const near = nearness(k)
    const title = titleFade(textSize * k)
    c.setTransform(1, 0, 0, 1, 0, 0)
    c.clearRect(0, 0, canvas.width, canvas.height)
    c.setTransform(dense * k, 0, 0, dense * k, -eye.x * dense * k, -eye.y * dense * k)
    const [left, top, right, bottom] = [eye.x, eye.y, eye.x + size.w / k, eye.y + size.h / k]
    // While nodes travel their links go straight to them; the bends come back when they have arrived.
    const spots = from && drawn.nodes.map((_, n) => spot(n))
    const ways = laid.ways
    const [x, y] = spots ? [spots.map((spot) => spot.x), spots.map((spot) => spot.y)] : [laid.x, laid.y]

    // Links, gathered by their look so that each look is one stroke.
    const strokes = new Map<string, { path: Path2D; colour: string; dashed: boolean; epic: boolean; bright: boolean }>()
    const names: { line: Line; ax: number; ay: number; bx: number; by: number; tag?: [number, number] }[] = []
    drawn.lines.forEach((line, e) => {
      const [a, b] = [at.get(line.from), at.get(line.to)]
      if (a === undefined || b === undefined) return
      const [from, to] = [drawn.nodes[a], drawn.nodes[b]]
      const forward = upright ? y[a] + from.h <= y[b] : x[a] + from.w <= x[b]
      const [ax, ay] = upright ? [x[a] + from.w / 2, forward ? y[a] + from.h : y[a]] : round ? [x[a] + from.w / 2, y[a] + from.h / 2] : [forward ? x[a] + from.w : x[a], y[a] + from.h / 2]
      const [bx, by] = upright ? [x[b] + to.w / 2, forward ? y[b] : y[b] + to.h] : round ? [x[b] + to.w / 2, y[b] + to.h / 2] : [forward ? x[b] : x[b] + to.w, y[b] + to.h / 2]
      if (Math.max(ax, bx) < left - 200 || Math.min(ax, bx) > right + 200) return
      const way = spots ? null : ways[e]
      if (!way && (Math.max(ay, by) < top - 40 || Math.min(ay, by) > bottom + 40)) return
      const own = line.from === picked || line.to === picked
      // Of a row that is shown only the links from step to step are lit.
      const bright = !line.epic && (lit ? lit.has(line.from) && lit.has(line.to) && (from.step === undefined || to.step === from.step + 1) : own)
      const key = line.epic ? 'epic' : `${line.colour ?? ''}|${line.dashed ?? ''}|${bright}`
      if (!strokes.has(key)) strokes.set(key, { path: new Path2D(), colour: line.epic ? 'steel' : line.colour ?? 'line-strong', dashed: !!line.dashed, epic: !!line.epic, bright })
      const { path } = strokes.get(key)!
      path.moveTo(ax, ay)
      if (round) path.lineTo(bx, by)
      else {
        let [px, py] = [ax, ay]
        const step = (qx: number, qy: number) => {
          if (upright) {
            const bend = Math.max(14, Math.abs(qy - py) / 2) * (qy >= py ? 1 : -1)
            path.bezierCurveTo(px, py + bend, qx, qy - bend, qx, qy)
          } else {
            const bend = Math.max(18, Math.abs(qx - px) / 2) * (qx >= px ? 1 : -1)
            path.bezierCurveTo(px + bend, py, qx - bend, qy, qx, qy)
          }
          ;[px, py] = [qx, qy]
        }
        for (let i = 0; way && i < way.length; i += 2) step(way[i], way[i + 1])
        step(bx, by)
      }
      const tag = spots ? undefined : laid!.tags?.[e]
      if (line.name && near && tag !== null) names.push({ line, ax, ay, bx, by, tag })
    })
    for (const { path, colour: name, dashed, epic, bright } of strokes.values()) {
      // Many links seen at once are a texture, not lines to follow.
      c.globalAlpha = bright ? 1 : lit ? 0.14 : epic ? 0.48 : round && drawn.lines.length > 600 ? Math.min(1, 0.25 + k * 0.5) : 1
      c.strokeStyle = colour(bright ? 'ember' : name)
      c.lineWidth = (bright ? 1.8 : 1.2) / Math.min(1, Math.max(k, 0.3))
      // Far out dashes would only be noise.
      c.setLineDash(k <= 0.4 ? [] : epic ? [1.5, 3] : dashed ? [5, 5] : [])
      c.stroke(path)
    }
    c.setLineDash([])
    c.globalAlpha = 1

    c.textBaseline = 'middle'
    const words: Said[] = []
    drawn.nodes.forEach((node, n) => {
      const [nx, ny] = [x[n], y[n]]
      if (nx > right || ny > bottom || nx + node.w < left || ny + node.h < top) return
      const faint = lit && !lit.has(node.id)
      const own = node.id === picked
      const chosen = picks.has.has(thingOf(node.id))
      const { shape, colour: name, icon } = look(own && round ? 'chosen' : node.state)
      const tint = colour(name)
      c.globalAlpha = (faint ? 0.22 : 1) * (spots?.[n].k ?? 1)
      const all = c.globalAlpha
      if (round) {
        c.beginPath()
        c.arc(nx + node.w / 2, ny + node.h / 2, node.w / 2, 0, 7)
        shaped(c, colour, shape, tint, k, !faint)
        if (chosen) {
          c.strokeStyle = colour('ember')
          c.lineWidth = Math.min(8, 2 / k)
          c.stroke()
        }
        return
      }
      // A box and its words are one picture at every size: they get smaller with it, and as they do they give way to its
      // shape alone, which is what is seen of it from far away.
      c.beginPath()
      c.roundRect(nx, ny, node.w, node.h, 10)
      c.fillStyle = colour(n === hover ? 'raised' : 'card')
      c.fill()
      if (near < 1) {
        c.globalAlpha = all * (1 - near)
        shaped(c, colour, shape, tint, k, !faint)
      }
      const marked = own || chosen
      c.globalAlpha = marked ? all : all * near
      c.lineWidth = marked ? Math.min(8, 1.8 / Math.min(1, k)) : 1
      c.strokeStyle = marked || shape === 'live' ? colour('ember') : colour('line-strong')
      c.stroke()
      c.globalAlpha = all * near
      if (near) glyph(c, shape, tint, nx + 15, ny + (node.sub === undefined ? node.h / 2 : 15), icon)
      const said = { n, node, x: nx, y: ny, strong: all * title.inside, ink: shape === 'dot' || shape === 'bar' ? 'ink-2' : 'ink' }
      // Boxes that travel pass over each other, and each covers the words of the one below.
      if (spots) say(c, colour, [said], k * dense)
      else words.push(said)
    })
    say(c, colour, words, k * dense)
    c.globalAlpha = 1
    // The joints where lines meet a node.
    if (near && !round) {
      c.globalAlpha = near
      const joints = new Path2D()
      const hot = new Path2D()
      for (const line of drawn.lines) {
        if (line.epic) continue
        const [a, b] = [at.get(line.from), at.get(line.to)]
        if (a === undefined || b === undefined) continue
        const [from, to] = [drawn.nodes[a], drawn.nodes[b]]
        const forward = upright ? y[a] + from.h <= y[b] : x[a] + from.w <= x[b]
        const into = lit ? (lit.has(line.from) && lit.has(line.to) ? hot : null) : line.from === picked || line.to === picked ? hot : joints
        for (const [n, node, right] of [[a, from, forward], [b, to, !forward]] as const) {
          const [jx, jy] = upright ? [x[n] + node.w / 2, y[n] + (right ? node.h : 0)] : [x[n] + (right ? node.w : 0), y[n] + node.h / 2]
          into?.moveTo(jx + 3, jy)
          into?.arc(jx, jy, 3, 0, 7)
        }
      }
      c.fillStyle = colour('ink-3')
      c.fill(joints)
      c.fillStyle = colour('ember')
      c.fill(hot)
    }
    c.globalAlpha = round ? 1 : title.beside
    if (c.globalAlpha) titles(c, colour, x, y)
    c.globalAlpha = near
    c.textAlign = 'center'
    if (!names.length) {
      c.textAlign = 'start'
      c.globalAlpha = 1
      drawMap(colour)
      return void performance.measure('graph', { start: began })
    }
    const ends = new Map<string, number>()
    const counts = new Map<string, Set<string>>()
    for (const { from, to, ends: own } of drawn.lines)
      for (const [n, id] of [from, to].entries()) {
        ends.set(id, (ends.get(id) ?? 0) + 1)
        if (own) (counts.get(id + n) ?? counts.set(id + n, new Set()).get(id + n)!).add(own[n])
      }
    for (const { line, ax, ay, bx, by, tag: stands } of names) {
      if (lit && !(lit.has(line.from) && lit.has(line.to))) continue
      if (upright) {
        // Between two cards that stand one over the other the name has a line of its own, with how many stand at each end.
        const low = ends.get(line.from)! > ends.get(line.to)!
        const [tx, ty] = stands ?? (low ? [bx, by - 17] : [ax, ay + 17])
        const [over, below] = line.ends ?? ['', '']
        c.font = LETTERS
        const text = cut(c, [below, line.back ? `↑ ${line.name}` : `↓ ${line.name}`, over].filter(Boolean).join('  '), 200)
        const width = c.measureText(text).width + 14
        c.fillStyle = colour('well')
        c.beginPath()
        c.roundRect(tx - width / 2, ty - 10, width, 20, 10)
        c.fill()
        c.fillStyle = colour('ink-2')
        c.fillText(text, tx, ty + 0.5)
        continue
      }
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
        return tx + side * (width + 2)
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
      // The arrow says which way the name is read: from what it speaks of to what it names.
      const beyond = tag(line.back ? `← ${line.name}` : `${line.name} →`, next, sy, false, side)
      if (!alike && far !== '') tag(far, beyond, sy, true, side)
    }
    c.textAlign = 'start'
    c.globalAlpha = 1
    drawMap(colour)
    performance.measure('graph', { start: began })
  }

  const icons = new Map<string, Path2D>()
  function glyph(c: CanvasRenderingContext2D, shape: string, tint: string, gx: number, gy: number, icon?: string) {
    c.strokeStyle = c.fillStyle = tint
    if (icon) {
      if (!icons.has(icon)) icons.set(icon, new Path2D(paths[icon]))
      c.save()
      c.translate(gx - 8, gy - 8)
      c.scale(16 / 20, 16 / 20)
      c.lineWidth = 1.5
      c.lineCap = c.lineJoin = 'round'
      c.stroke(icons.get(icon)!)
      c.restore()
      return
    }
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

  /** A title that is read from far away: the node it belongs to, and how far from its corner it stands on the screen. */
  type Title = { n: number; lines: string[]; dx: number; dy: number }
  let placed: { titles: Title[]; of: unknown[] } = { titles: [], of: [] }
  /** Where titles have room, the weightiest first: one stands only where it covers neither a node nor another title, so
      that far out there are few and they become more as one comes nearer. It depends on the size and not on where one
      looks, so they are placed once and stay still while the picture is moved. */
  function placeTitles(c: CanvasRenderingContext2D): Title[] {
    const { k } = eye
    const of = [laid, drawn, k, picked, lit, theme]
    if (of.every((one, n) => one === placed.of[n])) return placed.titles
    type Area = [left: number, top: number, right: number, bottom: number]
    // What is taken, by the cells of a grid that it touches.
    const CELL = 64
    const taken = new Map<number, Area[]>()
    const take = (area: Area) => {
      for (let i = Math.floor(area[0] / CELL); i <= area[2] / CELL; i++)
        for (let j = Math.floor(area[1] / CELL); j <= area[3] / CELL; j++) {
          const own = taken.get(i * 100_003 + j)
          own ? own.push(area) : taken.set(i * 100_003 + j, [area])
        }
    }
    // Titles stay within what is brought into view: the whole picture, or the row that is lit.
    const row = drawn.nodes.flatMap(({ step }, n) => (step ? [boxOfNode(n)] : []))
    const { x: l, y: t, w, h } = row.length ? around(row) : { x: 0, y: 0, w: laid!.width, h: laid!.height }
    const [mx, my] = row.length ? [SIDE / 1.5, 84] : [SIDE, 24]
    const bounds = [l * k - mx, t * k - my, (l + w) * k + mx, (t + h) * k + my]
    const free = (left: number, top: number, right: number, bottom: number) => {
      if (left < bounds[0] || top < bounds[1] || right > bounds[2] || bottom > bounds[3]) return false
      for (let i = Math.floor(left / CELL); i <= right / CELL; i++)
        for (let j = Math.floor(top / CELL); j <= bottom / CELL; j++)
          for (const area of taken.get(i * 100_003 + j) ?? []) if (left < area[2] && right > area[0] && top < area[3] && bottom > area[1]) return false
      return true
    }
    const ranked: { n: number; rank: number; box: Area }[] = []
    drawn.nodes.forEach((node, n) => {
      const [a, b] = [laid!.x[n] * k, laid!.y[n] * k]
      const box: Area = [a, b, a + node.w * k, b + node.h * k]
      const faint = lit && !lit.has(node.id)
      // Round nodes are many and small: only the larger ones keep titles off.
      if (!faint && (!round || node.w * k > 5)) take(box)
      if (!faint) ranked.push({ n, box, rank: node.id === picked ? 1e9 : (look(node.state).shape === 'live' ? 1e6 : 0) + (node.weight ?? 0) })
    })
    const titles: Title[] = []
    for (const { n, box: [a, b, right, bottom] } of ranked.sort((a, b) => b.rank - a.rank)) {
      const { step } = drawn.nodes[n]
      const title = `${step ? `${step}. ` : ''}${drawn.nodes[n].title}`
      const [middle, centre] = [(b + bottom) / 2, (a + right) / 2]
      const room = (w: number, h: number) => {
        const spots = [[a, b - 3 - h], [right + 6, middle], [a - 6 - w, middle], [centre - w / 2, bottom + 3 + h]]
        // A title of a row that is lit may stand further off; a fine line leads to it.
        if (step) for (let far = 1; far < 6; far++) spots.push([a, b - 3 - h - far * 34], [a, bottom + 3 + h + far * 34])
        return spots.find(([x, y]) => free(x - 3, y - h, x + w + 3, y + h))
      }
      // Even a wrapped title takes at least half a line: two shorter lines would fit together.
      // Check for that space before trying the different widths and cuts.
      if (kind === 'order' && !room(Math.min(100, c.measureText(title).width), HALF + 1)) continue
      // Whole where there is room for that, on two lines or three or wider ones; else cut, on two lines or on one.
      const forms = [wrapped(c, title, 200), wrapped(c, title, 200, 3), wrapped(c, title, 300), wrapped(c, title, 300, 3)].filter((form) => form.whole)
      forms.push(wrapped(c, title, 200), wrapped(c, title, 200, 1))
      // Far out on a phone even the last line can be wider than the whole graph. Leave room for one
      // title centred below its box, with three points to spare on each side.
      const width = Math.floor(2 * mx - 6)
      if (!round && !titles.length && width < 200) forms.push(wrapped(c, title, width, 1))
      for (const form of forms) {
        const [w, h] = [form.width, form.lines.length * HALF + 1]
        const spot = room(w, h)
        if (!spot) continue
        take([spot[0] - 3, spot[1] - h, spot[0] + w + 3, spot[1] + h])
        titles.push({ n, lines: form.lines, dx: spot[0] - a, dy: spot[1] - b })
        break
      }
    }
    placed = { titles, of }
    return titles
  }
  function titles(c: CanvasRenderingContext2D, colour: (name: string) => string, x: ArrayLike<number>, y: ArrayLike<number>) {
    const { k } = eye
    c.save()
    c.setTransform(canvas.width / size.w, 0, 0, canvas.height / size.h, 0, 0)
    c.font = `500 ${TITLE}px "Hanken Grotesk Variable"`
    c.lineWidth = 4
    c.lineJoin = 'round'
    c.strokeStyle = colour('well')
    for (const { n, lines, dx, dy } of placeTitles(c)) {
      const [tx, ty] = [(x[n] - eye.x) * k + dx, (y[n] - eye.y) * k + dy]
      if (tx > size.w || tx < -220 || ty < -20 || ty > size.h + 20) continue
      const node = drawn.nodes[n]
      if (node.step && Math.abs(dy) > 60) {
        const [from, to] = dy < 0 ? [ty + lines.length * HALF, ty - dy] : [ty - dy + node.h * k, ty - lines.length * HALF]
        c.save()
        c.lineWidth = 1
        c.strokeStyle = colour('ink-3')
        c.beginPath()
        c.moveTo(tx + 6, from)
        c.lineTo(tx + 6, to)
        c.stroke()
        c.restore()
      }
      c.fillStyle = colour(node.id === picked || (node.weight ?? 0) >= 100 ? 'ink' : 'ink-2')
      lines.forEach((line, m) => {
        const at = ty + (m - (lines.length - 1) / 2) * (2 * HALF - 1)
        c.strokeText(line, tx, at)
        c.fillText(line, tx, at)
      })
    }
    c.restore()
  }

  /** What the kept picture of the map shows: a graph with its states, as it is laid out, in a theme. */
  let mapOf: unknown[] = []
  let mapPicture: HTMLCanvasElement | null = null
  function drawMap(colour: (name: string) => string) {
    const c = map?.getContext('2d')
    if (!c || !laid) return
    const [w, h] = [map.width, map.height]
    const s = Math.min(w / laid.width, h / laid.height)
    const [ox, oy] = [(w - laid.width * s) / 2, (h - laid.height * s) / 2]
    const of = [laid, drawn, theme]
    if (of.some((one, n) => one !== mapOf[n])) {
      mapPicture = Object.assign(document.createElement('canvas'), { width: w, height: h })
      const m = mapPicture.getContext('2d')!
      drawn.nodes.forEach((node, n) => {
        const { shape, colour: name } = look(node.state)
        m.fillStyle = colour(shape === 'ring' ? 'ash' : name)
        m.globalAlpha = shape === 'live' ? 1 : 0.6
        m.fillRect(ox + laid!.x[n] * s, oy + laid!.y[n] * s, Math.max(1.4, node.w * s), Math.max(1.4, node.h * s))
      })
      mapOf = of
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
  /** The place of the graph that lies under the pointer in the small map. */
  function under(event: MouseEvent) {
    const area = map.getBoundingClientRect()
    const s = Math.min(map.width / laid!.width, map.height / laid!.height)
    const px = (((event.clientX - area.left) / area.width) * map.width - (map.width - laid!.width * s) / 2) / s
    const py = (((event.clientY - area.top) / area.height) * map.height - (map.height - laid!.height * s) / 2) / s
    return { px, py }
  }
  const inFrame = ({ px, py }: { px: number; py: number }) => px >= eye.x && py >= eye.y && px <= eye.x + size.w / eye.k && py <= eye.y + size.h / eye.k
  const middleAt = ({ px, py }: { px: number; py: number }, k = eye.k) => ({ k, x: px - size.w / k / 2, y: py - size.h / k / 2 })
  /** Where the frame was taken hold of, from its corner. */
  let frameGrip: { x: number; y: number } | null = null
  function mapDown(event: PointerEvent) {
    if (!laid || event.button) return
    map.setPointerCapture(event.pointerId)
    const at = under(event)
    // A click beside the frame goes there; the frame itself is dragged from where it was taken.
    if (!inFrame(at)) moved(middleAt(at))
    frameGrip = { x: at.px - goal.x, y: at.py - goal.y }
  }
  function mapMove(event: PointerEvent) {
    if (!laid || !frameGrip || !(event.buttons & 1) || (!event.movementX && !event.movementY)) return
    const { px, py } = under(event)
    hand({ ...eye, x: px - frameGrip.x, y: py - frameGrip.y })
  }
  /** The wheel over the map zooms the picture at the place one aims at, and goes there first when it is not in sight. */
  function mapWheel(event: WheelEvent) {
    event.preventDefault()
    if (!laid) return
    const at = under(event)
    if (!inFrame(at)) hand(middleAt(at))
    zoom(wheeled(event), (at.px - eye.x) * eye.k, (at.py - eye.y) * eye.k, false)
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

  /** Whether one looks from so far away that no box can be read. */
  const far = $derived(eye.k < WORDS)
  /** Where all is in sight, no map is needed. */
  const whole = $derived(!!laid && eye.x <= 0 && eye.y <= 0 && eye.x + size.w / eye.k >= laid.width && eye.y + size.h / eye.k >= laid.height)
  const mapped = $derived((laid ? !whole : mapStays) && !upright && hasMap(size))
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
    untrack(() => tip.show([node.sub, node.title].filter(Boolean).join('\n'), boxAt(hover), canvas))
    return tip.gone
  })

  let grip: { x: number; y: number; moved: boolean } | null = null
  /** The fingers on the picture, by where they are. Two of them take it as one takes a sheet of paper. */
  const fingers = new Map<number, { x: number; y: number }>()
  let pressed = 0
  function pinch(event: PointerEvent) {
    const area = canvas.getBoundingClientRect()
    const both = () => {
      const [a, b] = [...fingers.values()]
      return { x: (a.x + b.x) / 2 - area.left, y: (a.y + b.y) / 2 - area.top, far: Math.max(1, Math.hypot(a.x - b.x, a.y - b.y)) }
    }
    const was = both()
    fingers.set(event.pointerId, { x: event.clientX, y: event.clientY })
    const is = both()
    const k = Math.min(2.5, Math.max(0.03, (eye.k * is.far) / was.far))
    hand({ k, x: eye.x + was.x / eye.k - is.x / k, y: eye.y + was.y / eye.k - is.y / k })
  }
  /** A finger that is gone opens nothing any more; one that stays goes on moving the picture. */
  function leave(event: PointerEvent) {
    clearTimeout(pressed)
    fingers.delete(event.pointerId)
    const [left] = fingers.values()
    grip = left ? { ...left, moved: true } : null
  }
  function down(event: PointerEvent) {
    clearTimeout(pressed)
    fingers.set(event.pointerId, { x: event.clientX, y: event.clientY })
    canvas.setPointerCapture(event.pointerId)
    if (fingers.size > 1) return void (grip = null)
    if (event.pointerType === 'touch') {
      hover = -1
      // A long touch says the whole title, as the pointer does by standing there.
      pressed = window.setTimeout(() => {
        hover = hit(event)
        if (grip && hover >= 0) grip.moved = true
      }, TOUCH)
    }
    grip = { x: event.clientX, y: event.clientY, moved: false }
  }
  function move(event: PointerEvent) {
    if (fingers.size === 2 && fingers.has(event.pointerId)) return pinch(event)
    if (!grip) return void (event.pointerType === 'touch' || (hover = hit(event)))
    const [dx, dy] = [event.clientX - grip.x, event.clientY - grip.y]
    if (!grip.moved && Math.hypot(dx, dy) < (event.pointerType === 'touch' ? 10 : 4)) return
    clearTimeout(pressed)
    grip = { x: event.clientX, y: event.clientY, moved: true }
    hand({ ...eye, x: eye.x - dx / eye.k, y: eye.y - dy / eye.k })
  }
  function up(event: PointerEvent) {
    if (grip && !grip.moved) {
      const n = hit(event)
      if (n >= 0 && (event.ctrlKey || event.metaKey || event.shiftKey)) picks.turn({ thing: thingOf(drawn.nodes[n].id), line: () => lineOf(drawn.nodes[n].id) })
      else onpick(n < 0 ? '' : drawn.nodes[n].id)
    }
    leave(event)
  }
  function moved(to: typeof eye) {
    aim = restore = null
    afresh = false
    lead(to)
  }
  /** By a button the picture travels, by the wheel it follows the hand. */
  function zoom(by: number, px = size.w / 2, py = size.h / 2, moving = true) {
    const base = moving ? goal : eye
    const k = Math.min(2.5, Math.max(0.03, base.k * by))
    const next = { k, x: base.x + px / base.k - px / k, y: base.y + py / base.k - py / k }
    if (moving) moved(next)
    else hand(next)
  }
  const wheeled = (event: WheelEvent) => Math.exp(-event.deltaY * (event.deltaMode ? 0.05 : 0.0016))
  function wheel(event: WheelEvent) {
    event.preventDefault()
    const area = canvas.getBoundingClientRect()
    zoom(wheeled(event), event.clientX - area.left, event.clientY - area.top, false)
  }
  /** From the node the keyboard is on to the nearest one in a direction; the first is the one nearest to the middle. */
  function onward(dx: number, dy: number) {
    if (!laid) return
    const centre = (n: number) => [laid!.x[n] + drawn.nodes[n].w / 2, laid!.y[n] + drawn.nodes[n].h / 2]
    const own = hover >= 0 ? hover : (at.get(picked) ?? -1)
    const [ox, oy] = own >= 0 ? centre(own) : [goal.x + size.w / goal.k / 2, goal.y + size.h / goal.k / 2]
    let [best, least] = [-1, Infinity]
    drawn.nodes.forEach((_, n) => {
      if (n === own) return
      const [cx, cy] = centre(n)
      const [ahead, aside] = [(cx - ox) * dx + (cy - oy) * dy, Math.abs((cx - ox) * dy) + Math.abs((cy - oy) * dx)]
      const far = own < 0 ? Math.hypot(cx - ox, cy - oy) : ahead > 1 ? ahead + aside * 2.5 : Infinity
      if (far < least) (best = n), (least = far)
    })
    if (best < 0) return
    if (!sees(boxOfNode(best), goal, free(size, true))) moved(frame(boxOfNode(best), free(size, true), { x: 20, y: 20 }, goal.k))
    hover = best
  }
  function key(event: KeyboardEvent) {
    // Modified numbers belong to the menu even on a layout where Shift+0 types 0.
    if ((event.shiftKey || event.altKey) && /^Digit\d$/.test(event.code)) return
    const step = 140 / goal.k
    const arrow = (dx: number, dy: number) => () => (event.shiftKey ? moved({ ...goal, x: goal.x + dx * step, y: goal.y + dy * step }) : onward(dx, dy))
    const ways: Record<string, () => void> = {
      ArrowLeft: arrow(-1, 0),
      ArrowRight: arrow(1, 0),
      ArrowUp: arrow(0, -1),
      ArrowDown: arrow(0, 1),
      Enter: () => hover >= 0 && (onpick(drawn.nodes[hover].id), intoPanel()),
      '+': () => zoom(1.25),
      '=': () => zoom(1.25),
      '-': () => zoom(0.8),
      '0': () => show(),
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
    aria-label="Graph of {nodes.length} things and {lines.length} links. Arrow keys go from one to the next, Enter opens it, Shift with the arrows moves the picture, plus and minus zoom, 0 shows all."
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={leave}
    onpointerleave={(event) => event.pointerType === 'touch' || (event.relatedTarget as Element | null)?.closest?.('.mark') || (hover = -1)}
    onwheel={wheel}
    onblur={() => (hover = -1)}
    onkeydown={key}
  ></canvas>
  {#if marked && !touch}<div class="mark" style:transform="translate({marked.x}px, {marked.y}px)"><Copy line={() => lineOf(marked!.id)} /></div>{/if}
  <div class="tools">
    {#if !upright}
      <button class="pill tight solid" onclick={() => zoom(0.8)} aria-label="Zoom out" data-tip={'Zoom out\nWith graph focused'} data-shortcut="−">−</button>
      <button class="pill tight solid" onclick={() => show()} data-tip={'Show all\nWith graph focused'} data-shortcut="0">Show all</button>
      <button class="pill tight solid" onclick={() => zoom(1.25)} aria-label="Zoom in" data-tip={'Zoom in\nWith graph focused'} data-shortcut="+">+</button>
      <Again opened />
    {/if}
  </div>
  <canvas class="map" style:visibility={mapped ? undefined : 'hidden'} bind:this={map} width="400" height="240" onpointerdown={mapDown} onpointermove={mapMove} onpointerup={() => (frameGrip = null)} onwheel={mapWheel} aria-hidden="true"></canvas>
  {#if !laid && nodes.length}<div class="wait"><Nothing kind="loading" says="Laying out {nodes.length} nodes" /></div>{/if}
</div>
{#if upright}
  <div class="foot small quiet" bind:offsetHeight={foot}>
    {many(nodes.length, 'card')}, {many(lines.length, 'link')}
    <button class="pill tight push" onclick={() => (far ? show([near!]) : show())}>{far ? 'Back to the start' : 'Show all'}</button>
  </div>
{/if}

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
    border-radius: var(--radius-in);
    background: var(--raised);
  }
  .mark > :global(.copy) {
    height: 22px;
  }
  .tools {
    position: absolute;
    left: 14px;
    bottom: 14px;
    display: flex;
    gap: 6px;
  }
  .foot {
    display: flex;
    flex: none;
    align-items: center;
    height: 48px;
    padding: 0 14px;
    border-top: 1px solid var(--line);
    background: var(--ground);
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
