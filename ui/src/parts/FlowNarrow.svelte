<script lang="ts">
  // The picture of Flow for a phone. The columns are thin bars, so that the bands have the width. Each name stands whole
  // above its bar, on a height where no other name is in its way, and the picture is as tall as that makes it.
  // A tap on a name or a band lights its way, the next one on it opens the calls.
  import { data } from '../lib/data.svelte.ts'
  import { callsOf, called, keys, type Way } from '../lib/ways.ts'
  import { app, count } from '../lib/words.ts'
  let { ways, since, least = $bindable(0) }: { ways: Way[]; since: number; /** The height of all of it. */ least?: number } = $props()
  const COLUMNS = [0, 1, 2]
  const [BAR, LOW, LINE, GAP] = [6, 8, 19, 7]
  /** What all calls together are high in one column, without its gaps and what is too low to be seen. */
  const TALL = 190
  let width = $state(270)
  let height = $state(0)
  $effect(() => {
    least = height
  })

  const pen = document.createElement('canvas').getContext('2d')!
  let fonts = $state(0)
  document.fonts.ready.then(() => fonts++)
  const long = (text: string, weight = 500) => {
    void fonts
    pen.font = `${weight} 14px ${getComputedStyle(document.body).fontFamily}`
    return pen.measureText(text).width
  }
  /** A name that is wider than the picture goes on in the next line; `beside` is what the first one leaves free. */
  function broken(text: string, beside = 0) {
    const lines = ['']
    for (const letter of text) {
      if (lines.at(-1) && long(lines.at(-1)! + letter) > width - (lines.length > 1 ? 0 : beside)) lines.push('')
      lines[lines.length - 1] += letter
    }
    return lines
  }
  const names = $derived(keys.map((key, column) => {
    const sums = new Map<string, number>()
    for (const way of ways) sums.set(key(way), (sums.get(key(way)) ?? 0) + way.count)
    return [...sums].sort((a, b) => b[1] - a[1]).map(([name, n]) => {
      const number = long(count(n), 600) + 7
      const [of, own] = name.split('|')
      const [first, ...more] = broken(column ? called(name) : app(of), number)
      const account = column ? null : data.nameOf(of, own)
      const lines = [...more, ...(account ? broken(account) : [])]
      return { name, n, first, lines, wide: Math.ceil(Math.max(long(first) + number, ...lines.map((line) => long(line)))) + 1 }
    })
  }))
  type Spot = { column: number; name: string; n: number; first: string; lines: string[]; x: number; /** Its bar. */ y: number; h: number; left: number; top: number; wide: number; high: number }
  /** The column that has come least far takes its next name, on the first height where none is in its way. `more` is what a
      column gets between two names. */
  function place(more: number[]) {
    const spots: Spot[][] = COLUMNS.map(() => [])
    const at = COLUMNS.map(() => 0)
    const whole = ways.reduce((sum, way) => sum + way.count, 0) || 1
    for (;;) {
      const column = COLUMNS.filter((c) => spots[c].length < names[c].length).sort((a, b) => at[a] - at[b])[0]
      if (column === undefined) break
      const own = names[column][spots[column].length]
      const high = (1 + own.lines.length) * LINE + 2
      const h = Math.max(LOW, (own.n / whole) * TALL)
      const left = (column * (width - own.wide)) / 2
      let top = at[column]
      const inWay = () => spots.flat().find((one) => one.top < top + high + 3 && top < one.top + one.high + 3 && one.left < left + own.wide + 8 && left < one.left + one.wide + 8)
      for (let other = inWay(); other; other = inWay()) top = other.top + other.high + 3
      spots[column].push({ ...own, column, x: (column * (width - BAR)) / 2, y: top + high, h, left, top, high })
      at[column] = top + high + h + GAP + more[column]
    }
    return { spots, ends: spots.map((all) => (all.length ? all.at(-1)!.y + all.at(-1)!.h : 0)) }
  }
  // The lower columns are spread as far as goes without making the picture much taller.
  const placed = $derived.by(() => {
    const close = place([0, 0, 0])
    const end = Math.max(...close.ends)
    const spread = (part: number) => place(close.ends.map((y, c) => (part * (end - y)) / Math.max(1, names[c].length - 1)))
    for (let part = 1; part > 0.05; part -= 0.1) {
      const found = spread(part)
      if (Math.max(...found.ends) <= end + 12) return found
    }
    return close
  })
  const spots = $derived(placed.spots.flat())
  const H = $derived(Math.max(...placed.ends) + 2)

  const idOf = (way: Way) => [way.app, way.account, way.model, way.tool].join('|')
  // Each way is one band through all three columns, so that it can be lit whole.
  const bands = $derived.by(() => {
    const at = placed.spots.map((all) => new Map(all.map((spot) => [spot.name, spot])))
    const spotOf = (column: number, way: Way) => at[column].get(keys[column](way))!
    /** Where each way meets the bars of a column, in the order of what is on that side, then of what is beyond. */
    const side = (column: number, near: number, far: number) => {
      const ends = new Map(placed.spots[column].map(({ name, y }) => [name, y]))
      const found = new Map<Way, number>()
      for (const way of ways.toSorted((p, q) => spotOf(near, p).y - spotOf(near, q).y || spotOf(far, p).y - spotOf(far, q).y)) {
        const spot = spotOf(column, way)
        found.set(way, ends.get(spot.name)!)
        ends.set(spot.name, ends.get(spot.name)! + (way.count / spot.n) * spot.h)
      }
      return found
    }
    const steps = [{ from: side(0, 1, 2), into: side(1, 0, 2) }, { from: side(1, 2, 0), into: side(2, 1, 0) }]
    return ways.map((way) => {
      const thick = COLUMNS.map((column) => (way.count / spotOf(column, way).n) * spotOf(column, way).h)
      // The share that is fresh lies on top, and is seen however small it is.
      const hot = way.fresh ? Math.max(way.fresh / way.count, Math.min(1, 1.6 / Math.max(...thick))) : 0
      const path = (start: number, part: number) =>
        steps.map(({ from, into }, c) => {
          const [ax, bx] = [spotOf(c, way).x + BAR, spotOf(c + 1, way).x]
          const [a, b] = [from.get(way)! + thick[c] * start, into.get(way)! + thick[c + 1] * start]
          const [ha, hb, mid] = [thick[c] * part, thick[c + 1] * part, (ax + bx) / 2]
          return `M${ax} ${a}C${mid} ${a} ${mid} ${b} ${bx} ${b}v${hb}C${mid} ${b + hb} ${mid} ${a + ha} ${ax} ${a + ha}Z`
        }).join('')
      return { id: idOf(way), way, path: path(hot, 1 - hot), fire: hot ? path(0, hot) : '' }
    })
  })

  type Lit = { column: number; name: string } | { band: string }
  let chosen = $state.raw<Lit | null>(null)
  const fits = (way: Way, lit: Lit) => ('band' in lit ? idOf(way) === lit.band : keys[lit.column](way) === lit.name)
  /** What was lit can have gone with the time. */
  const lit = $derived(chosen && ways.some((way) => fits(way, chosen!)) ? chosen : null)
  const through = $derived(lit ? ways.filter((way) => fits(way, lit)) : ways)
  const passed = $derived(keys.map((key) => new Set(through.map(key))))

  function pick(next: Lit | null) {
    if (!next || !lit || JSON.stringify(next) !== JSON.stringify(lit)) return void (chosen = next)
    const way = through[0]
    location.hash = callsOf('band' in next ? keys.map((key) => key(way)) : COLUMNS.map((column) => (column === next.column ? next.name : undefined)), since)
  }
  /** Fingers are not exact: a name takes what is close to it, then a band, and of what is beside both the nearest. */
  function tap(event: MouseEvent) {
    const area = (event.currentTarget as Element).getBoundingClientRect()
    const [x, y] = [event.clientX - area.left, event.clientY - area.top]
    const away = (one: Spot) => {
      const from = (left: number, top: number, wide: number, high: number) => Math.hypot(Math.max(left - x, x - left - wide, 0), Math.max(top - y, y - top - high, 0))
      return Math.min(from(one.left, one.top, one.wide, one.high), from(one.x, one.y, BAR, one.h))
    }
    const near = spots.reduce((best, one) => (away(one) < away(best) ? one : best))
    const name = { column: near.column, name: near.name }
    if (away(near) <= 8) return pick(name)
    for (const far of [0, 7, 14, 22]) {
      if (far > away(near)) break
      for (let turn = 0; turn < (far ? 12 : 1); turn++) {
        const hit = document.elementFromPoint(event.clientX + far * Math.cos((turn * Math.PI) / 6), event.clientY + far * Math.sin((turn * Math.PI) / 6))
        const band = hit?.closest<SVGElement>('[data-band]')?.dataset.band
        if (band) return pick({ band })
      }
    }
    pick(away(near) <= 22 ? name : null)
  }
  function key(event: KeyboardEvent, { column, name }: Spot) {
    if (event.key !== 'Enter' && event.key !== ' ') return
    event.preventDefault()
    pick({ column, name })
  }

  const says = $derived.by(() => {
    if (!lit) return ''
    const sum = (of: 'count' | 'fresh') => through.reduce((sum, way) => sum + way[of], 0)
    const warm = sum('fresh') ? `, ${count(sum('fresh'))} in the last hour` : ''
    const [{ app: of, account, model, tool }] = through
    if ('band' in lit) return `${data.accountOf(of, account)}, ${called(model ?? '?')}, ${tool}: ${count(sum('count'))} calls${warm}.`
    const other = lit.column === 2 ? 1 : 2
    const parts = new Map<string, number>()
    for (const way of through) parts.set(keys[other](way), (parts.get(keys[other](way)) ?? 0) + way.count)
    const all = [...parts].sort((a, b) => b[1] - a[1]).map(([name, n]) => `${called(name)} ${count(n)}`)
    return `${lit.column ? called(lit.name) : data.accountOf(of, account)}: ${count(sum('count'))} calls${warm}. ${all.join(', ')}.`
  })
</script>

<div class="narrow" bind:clientWidth={width} bind:clientHeight={height}>
  <!-- The names in it answer to the keyboard. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <svg {width} height={H} role="group" aria-label="Calls by account, model and tool" onclick={tap}>
    {#each bands as band (band.id)}
      <g data-band={band.id} class={{ out: lit && !fits(band.way, lit), lit: lit && fits(band.way, lit) }}><path d={band.path} />{#if band.fire}<path d={band.fire} class="fresh" />{/if}</g>
    {/each}
    <!-- All bars first: a long name can cross the bar of another column. -->
    {#each spots as spot (`${spot.column} ${spot.name}`)}<rect class={{ dim: !passed[spot.column].has(spot.name) }} x={spot.x} y={spot.y} width={BAR} height={spot.h} rx="2" />{/each}
    {#each spots as spot (`${spot.column} ${spot.name}`)}
      {const end = $derived(spot.left + (spot.column * spot.wide) / 2)}
      {const on = $derived(!!lit && 'name' in lit && lit.column === spot.column && lit.name === spot.name)}
      <g class={['name', { dim: !passed[spot.column].has(spot.name) }]} role="button" tabindex="0" aria-pressed={on} aria-label="{[spot.first, ...spot.lines].join(' ')}: {count(spot.n)} calls" onkeydown={(event) => key(event, spot)}>
        <text text-anchor={['start', 'middle', 'end'][spot.column]}>
          <tspan x={end} y={spot.top + 15}>{spot.first}<tspan class="sum" dx="7">{count(spot.n)}</tspan></tspan>
          {#each spot.lines as line, n (n)}<tspan x={end} y={spot.top + 15 + (n + 1) * LINE} class={{ own: !spot.column }}>{line}</tspan>{/each}
        </text>
      </g>
    {/each}
  </svg>
  <p class="says">{#if says}{says} <span class="quiet">Tap it again to see the calls.</span>{:else}<span class="quiet">Tap a name or a band to follow it.</span>{/if}</p>
</div>

<style>
  svg {
    display: block;
    touch-action: manipulation;
    -webkit-tap-highlight-color: transparent;
  }
  path {
    fill: var(--ash);
    opacity: 0.3;
    transition: opacity var(--quick) var(--ease);
  }
  .fresh {
    fill: var(--ember);
    opacity: 0.8;
  }
  .out path {
    opacity: 0.06;
  }
  .lit path {
    opacity: 0.6;
  }
  .lit .fresh {
    opacity: 1;
  }
  .name {
    cursor: pointer;
  }
  .name,
  rect {
    transition: opacity var(--quick) var(--ease);
  }
  .dim {
    opacity: 0.25;
  }
  rect {
    fill: var(--ink-3);
  }
  /* The edge of the card's colour around the letters keeps them readable on grey, on ember and where bands cross. */
  text {
    fill: var(--ink);
    font-size: 14px;
    font-weight: 500;
    paint-order: stroke;
    stroke: var(--card);
    stroke-width: 4px;
    stroke-linejoin: round;
  }
  .sum {
    font-weight: 600;
  }
  .own {
    fill: var(--ink-2);
  }
  .says {
    min-height: 60px;
    margin-top: 10px;
    overflow-wrap: anywhere;
    font-size: 14px;
    line-height: 20px;
  }
</style>
