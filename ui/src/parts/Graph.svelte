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
  import { onMount, untrack, type Snippet } from 'svelte'
  import { look } from '../lib/heat.ts'
  import type { Asked, Laid } from '../lib/layout.ts'

  let {
    nodes,
    lines,
    kind,
    picked = '',
    lit = null,
    onpick,
    onopen,
    callout,
    round = false,
  }: {
    nodes: Dot[]
    lines: Line[]
    kind: Asked['kind']
    picked?: string
    /** Only these are bright; the rest steps back. */
    lit?: Set<string> | null
    onpick: (id: string) => void
    onopen?: (id: string) => void
    /** Stands on the picture beside the picked node. */
    callout?: Snippet
    /** Small round nodes, for graphs where the shape says more than the words. */
    round?: boolean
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
  let calloutAt = $state<{ x: number; y: number; left: boolean } | null>(null)

  const worker = new Worker(new URL('../lib/layout.worker.ts', import.meta.url), { type: 'module' })
  let asked = 0
  let waiting: typeof drawn | null = null
  worker.onmessage = (message: MessageEvent<{ n: number; laid: Laid }>) => {
    if (message.data.n !== asked || !waiting) return
    const before = laid && drawn.kind === waiting.kind ? place(drawn, laid, picked) : null
    drawn = waiting
    laid = message.data.laid
    const now = place(drawn, laid, picked)
    // What one looks at stays where it is when the graph around it grows.
    if (before && now) eye = { ...eye, x: eye.x + now.x - before.x, y: eye.y + now.y - before.y }
    else if (!before) fit()
  }
  $effect(() => {
    waiting = { nodes, lines, kind }
    const plain = nodes.map(({ id, w, h, group }) => ({ id, w, h, group }))
    worker.postMessage({ n: ++asked, kind, nodes: plain, edges: lines.map(({ from, to }) => ({ from, to })) })
  })

  function place(of: typeof drawn, laid: Laid, id: string) {
    const n = of.nodes.findIndex((node) => node.id === id)
    return n < 0 ? null : { x: laid.x[n], y: laid.y[n] }
  }

  export function fit() {
    if (!laid || !size.w) return
    const k = Math.min(1.15, (size.w - 60) / Math.max(1, laid.width), (size.h - 60) / Math.max(1, laid.height))
    eye = { k, x: (laid.width - size.w / k) / 2, y: (laid.height - size.h / k) / 2 }
  }
  export function show(id: string, k = Math.max(eye.k, 0.9)) {
    const n = drawn.nodes.findIndex((node) => node.id === id)
    if (!laid || n < 0) return
    const node = drawn.nodes[n]
    eye = { k, x: laid.x[n] + node.w / 2 - size.w / k / 2, y: laid.y[n] + node.h / 2 - size.h / k / 2 }
  }

  onMount(() => {
    const watch = new ResizeObserver(() => {
      const first = !size.w
      size = { w: box.clientWidth, h: box.clientHeight }
      if (first) fit()
    })
    watch.observe(box)
    const look = new MutationObserver(() => theme++)
    look.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
    document.fonts.ready.then(() => theme++)
    return () => (watch.disconnect(), look.disconnect(), worker.terminate())
  })

  let frame = 0
  $effect(() => {
    void [laid, size.w, size.h, eye, hover, theme, picked, lit]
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
    const start = performance.now()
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
    const at = new Map(drawn.nodes.map((node, n) => [node.id, n]))
    const { x, y, ways } = laid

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
      if (!ways[e] && (Math.max(ay, by) < top - 40 || Math.min(ay, by) > bottom + 40)) return
      const own = line.from === picked || line.to === picked
      const bright = lit ? lit.has(line.from) && lit.has(line.to) : own
      const key = `${line.colour ?? ''}|${line.dashed ?? ''}|${bright}`
      if (!strokes.has(key)) strokes.set(key, { path: new Path2D(), colour: line.colour ?? 'line-strong', dashed: !!line.dashed, bright })
      const { path } = strokes.get(key)!
      path.moveTo(ax, ay)
      if (round) path.lineTo(bx, by)
      else {
        let [px, py] = [ax, ay]
        const way = ways[e]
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
      c.globalAlpha = bright ? 1 : lit ? 0.14 : 1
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
      const { shape, colour: name } = look(own && round ? 'chosen' : node.state)
      const tint = colour(name)
      c.globalAlpha = faint ? 0.22 : 1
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
        if (!faint) far.push({ node, n, rank: own ? 1e9 : n === hover ? 1e8 : (shape === 'live' ? 1e6 : 0) + (node.weight ?? 0) })
        return
      }
      c.beginPath()
      c.roundRect(nx, ny, node.w, node.h, 10)
      c.fillStyle = colour(n === hover ? 'raised' : 'card')
      c.fill()
      c.lineWidth = own ? 1.8 : 1
      c.strokeStyle = own || shape === 'live' ? colour('ember') : colour('line-strong')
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
    for (const { line, ax, ay, bx, by } of names) {
      if (lit && !(lit.has(line.from) && lit.has(line.to))) continue
      const tag = (text: string, tx: number, ty: number, strong: boolean) => {
        c.font = strong ? '600 11px "Commit Mono"' : '500 11px "Hanken Grotesk Variable"'
        const width = c.measureText(text).width + 9
        c.fillStyle = colour('well')
        c.beginPath()
        c.roundRect(tx - width / 2, ty - 8, width, 16, 8)
        c.fill()
        c.fillStyle = colour(strong ? 'ink' : 'ink-2')
        c.fillText(text, tx, ty + 0.5)
      }
      tag(line.name!, (ax + bx) / 2, (ay + by) / 2, false)
      if (line.ends) {
        const near = Math.sign(bx - ax || 1) * 15
        tag(line.ends[0], ax + near, ay, true)
        tag(line.ends[1], bx - near, by, true)
      }
    }
    c.textAlign = 'start'
    drawMap(colour)
    settle()
    performance.measure('graph', { start })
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
    c.strokeStyle = colour('ember')
    c.lineWidth = 2
    c.strokeRect(ox + eye.x * s, oy + eye.y * s, (size.w / eye.k) * s, (size.h / eye.k) * s)
  }
  function byMap(event: PointerEvent) {
    if (!laid || !(event.buttons & 1)) return
    map.setPointerCapture(event.pointerId)
    const area = map.getBoundingClientRect()
    const s = Math.min(map.width / laid.width, map.height / laid.height)
    const px = (((event.clientX - area.left) / area.width) * map.width - (map.width - laid.width * s) / 2) / s
    const py = (((event.clientY - area.top) / area.height) * map.height - (map.height - laid.height * s) / 2) / s
    eye = { ...eye, x: px - size.w / eye.k / 2, y: py - size.h / eye.k / 2 }
  }

  /** Puts the callout beside the picked node, on the side where there is room. */
  function settle() {
    const n = picked ? drawn.nodes.findIndex((node) => node.id === picked) : -1
    if (n < 0 || !laid || !callout) return void (calloutAt = null)
    const node = drawn.nodes[n]
    const [px, py] = [(laid.x[n] - eye.x) * eye.k, (laid.y[n] - eye.y) * eye.k]
    const wide = node.w * eye.k
    if (px + wide < 0 || px > size.w || py < -60 || py > size.h) return void (calloutAt = null)
    const left = px + wide + 330 > size.w && px > 330
    calloutAt = { x: left ? px - 14 : px + wide + 14, y: Math.max(10, Math.min(py, size.h - 230)), left }
  }

  function hit(event: MouseEvent) {
    if (!laid) return -1
    const area = canvas.getBoundingClientRect()
    const [px, py] = [(event.clientX - area.left) / eye.k + eye.x, (event.clientY - area.top) / eye.k + eye.y]
    const slack = round ? 5 / eye.k : 0
    for (let n = drawn.nodes.length - 1; n >= 0; n--) {
      const node = drawn.nodes[n]
      if (px >= laid.x[n] - slack && py >= laid.y[n] - slack && px <= laid.x[n] + node.w + slack && py <= laid.y[n] + node.h + slack) return n
    }
    return -1
  }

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
    eye = { ...eye, x: eye.x - dx / eye.k, y: eye.y - dy / eye.k }
  }
  function up(event: PointerEvent) {
    if (grip && !grip.moved) {
      const n = hit(event)
      onpick(n < 0 ? '' : drawn.nodes[n].id)
    }
    grip = null
  }
  function zoom(by: number, px = size.w / 2, py = size.h / 2) {
    const k = Math.min(2.5, Math.max(0.03, eye.k * by))
    eye = { k, x: eye.x + px / eye.k - px / k, y: eye.y + py / eye.k - py / k }
  }
  function wheel(event: WheelEvent) {
    event.preventDefault()
    const area = canvas.getBoundingClientRect()
    zoom(Math.exp(-event.deltaY * (event.deltaMode ? 0.05 : 0.0016)), event.clientX - area.left, event.clientY - area.top)
  }
  function key(event: KeyboardEvent) {
    const step = 90 / eye.k
    const ways: Record<string, () => void> = {
      ArrowLeft: () => (eye = { ...eye, x: eye.x - step }),
      ArrowRight: () => (eye = { ...eye, x: eye.x + step }),
      ArrowUp: () => (eye = { ...eye, y: eye.y - step }),
      ArrowDown: () => (eye = { ...eye, y: eye.y + step }),
      '+': () => zoom(1.25),
      '=': () => zoom(1.25),
      '-': () => zoom(0.8),
      '0': fit,
      Enter: () => picked && onopen?.(picked),
      Escape: () => onpick(''),
    }
    if (event.ctrlKey || event.metaKey || !ways[event.key]) return
    event.preventDefault()
    event.stopPropagation()
    ways[event.key]()
  }
</script>

<div class="graph" bind:this={box}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <canvas
    bind:this={canvas}
    class:over={hover >= 0}
    tabindex="0"
    role="application"
    aria-label="Graph of {nodes.length} things and {lines.length} links. Arrow keys move, plus and minus zoom, 0 shows all."
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointerleave={() => (hover = -1)}
    ondblclick={(event) => {
      const n = hit(event)
      if (n >= 0) onopen?.(drawn.nodes[n].id)
    }}
    onwheel={wheel}
    onkeydown={key}
  ></canvas>
  {#if callout && calloutAt && picked}
    <div class="callout card" class:left={calloutAt.left} style:left="{calloutAt.x}px" style:top="{calloutAt.y}px">{@render callout()}</div>
  {/if}
  <div class="tools">
    <button class="pill tight solid" onclick={() => zoom(0.8)} aria-label="Zoom out">−</button>
    <button class="pill tight solid" onclick={fit}>Show all</button>
    <button class="pill tight solid" onclick={() => zoom(1.25)} aria-label="Zoom in">+</button>
  </div>
  <canvas class="map" bind:this={map} width="400" height="240" onpointerdown={byMap} onpointermove={byMap} aria-hidden="true"></canvas>
  {#if !laid && nodes.length}<p class="wait quiet">Laying out {nodes.length} nodes</p>{/if}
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
  .tools {
    position: absolute;
    left: 14px;
    bottom: 14px;
    display: flex;
    gap: 6px;
  }
  .callout {
    position: absolute;
    width: 312px;
    max-height: 60%;
    overflow: auto;
    padding: 14px 16px;
    border-color: var(--line-strong);
  }
  .callout.left {
    transform: translateX(-100%);
  }
  .solid {
    background: var(--card);
  }
  .wait {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
  }
</style>
