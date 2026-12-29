<script lang="ts">
  // How many fell on which time, all there are at once. Drawing over a part narrows what is shown to it.
  import { boxOf } from '../lib/move.ts'
  import { tip } from '../lib/tip.svelte.ts'
  import { cooled } from '../lib/heat.ts'
  import { capital, dayOf, lasting, many, timeOf, when } from '../lib/words.ts'
  type Bins = { from: number; step: number; counts: [column: number, kind: string, n: number][] }
  let { bins, what, now, since, until, narrow }: { bins: Bins | null; what: string; now: number; since: string; until: string; narrow: (since: string, until: string) => void } = $props()
  const STEPS = 121
  let width = $state(900)
  let drag = $state<[number, number] | null>(null)
  const bars = $derived.by(() => {
    if (!bins) return []
    const sums = new Map<number, number>()
    for (const [column, , n] of bins.counts) sums.set(column, (sums.get(column) ?? 0) + n)
    const most = Math.max(...sums.values())
    return [...sums].map(([column, n]) => ({ column, n, h: Math.max(2, (n / most) * 42), at: bins.from + column * bins.step }))
  })
  const placeOf = (at: number) => ((at - bins!.from) / bins!.step / STEPS) * width
  const timeAt = (x: number) => bins!.from + (x / width) * STEPS * bins!.step
  function pull(event: PointerEvent) {
    const strip = event.currentTarget as Element
    const x = Math.max(0, Math.min(width, event.clientX - strip.getBoundingClientRect().left))
    if (event.type === 'pointerdown') strip.setPointerCapture(event.pointerId), (drag = [x, x])
    else if (drag && event.type === 'pointermove') drag = [drag[0], x]
    else if (drag) {
      const [a, b] = drag.toSorted((a, b) => a - b)
      if (b - a > 3 && bins) narrow(String(Math.floor(timeAt(a))), String(Math.ceil(timeAt(b))))
      drag = null
    }
  }
  /** The bar that the keyboard is on. */
  let on = $state(-1)
  function key(event: KeyboardEvent) {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key]
    const bar = bars[on]
    if (by) on = Math.max(0, Math.min(bars.length - 1, on < 0 ? bars.length - 1 : on + by))
    else if (event.key === 'Enter' && bar && bins) return narrow(String(Math.floor(bar.at)), String(Math.ceil(bar.at + bins.step)))
    else return
    event.preventDefault()
    const area = boxOf(event.currentTarget as Element)
    tip.show(`${when(bars[on].at)}: ${many(bars[on].n, what)}`, { ...area, x: area.x + (bars[on].column / STEPS) * width }, event.currentTarget as Element)
  }
  /** Days under the bars, or hours when all of it is within two days. */
  const marks = $derived.by(() => {
    if (!bins) return []
    const n = Math.max(2, Math.floor(width / 140))
    const short = STEPS * bins.step < 2 * 86_400_000
    return Array.from({ length: n }, (_, k) => ({ x: (k / n) * width, says: (short ? timeOf : dayOf)(bins.from + (k / n) * STEPS * bins.step) })).filter(({ x }) => x < width - 210)
  })
  const chosen = $derived.by(() => {
    if (drag) return { x: Math.min(...drag), w: Math.abs(drag[1] - drag[0]) }
    if (!since || !bins) return null
    const x = Math.max(0, placeOf(Number(since)))
    return { x, w: Math.max(2, placeOf(Number(until) || now) - x) }
  })
</script>

<div class="times" bind:clientWidth={width}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <svg {width} height="66" role="img" tabindex="0" aria-label="{capital(what)}s over time. Draw over a part to see only that; the arrow keys go through the bars, Enter chooses one." onkeydown={key} onblur={() => ((on = -1), tip.gone())} onpointerdown={pull} onpointermove={pull} onpointerup={pull}>
    <path d="M0 47.500H{width}" stroke="var(--line)" />
    {#each bars as bar (bar.column)}
      <rect x={(bar.column / STEPS) * width} y={47 - bar.h} width={Math.max(1.5, width / STEPS - 1.5)} height={bar.h} rx="1.500" fill="var(--{cooled(now - bar.at - (bins?.step ?? 0))})" data-tip="{when(bar.at)}: {many(bar.n, what)}" />
    {/each}
    {#each marks as { x, says } (x)}<text {x} y="62">{says}</text>{/each}
    {#if bins}<text x={width} y="62" text-anchor="end">{capital(what)}s, a bar is {lasting(bins.step)}</text>{/if}
    {#if bars[on]}<rect x={(bars[on].column / STEPS) * width - 1.5} width={width / STEPS + 1.5} height="48" class="span" />{/if}
    {#if chosen}<rect x={chosen.x} width={chosen.w} height="48" class="span" />{/if}
  </svg>
</div>

<style>
  .times {
    flex: none;
    height: 66px;
    margin: 0 8px 8px;
  }
  svg {
    display: block;
    cursor: crosshair;
    touch-action: none;
  }
  .span {
    fill: var(--ink);
    opacity: 0.12;
    pointer-events: none;
  }
</style>
