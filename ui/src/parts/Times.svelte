<script lang="ts">
  // How many fell on which time, all there are at once. Drawing over a part narrows what is shown to it.
  import { cooled } from '../lib/heat.ts'
  import { many, when } from '../lib/words.ts'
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
  const chosen = $derived.by(() => {
    if (drag) return { x: Math.min(...drag), w: Math.abs(drag[1] - drag[0]) }
    if (!since || !bins) return null
    const x = Math.max(0, placeOf(Number(since)))
    return { x, w: Math.max(2, placeOf(Number(until) || now) - x) }
  })
</script>

<div class="times" bind:clientWidth={width}>
  <svg {width} height="48" role="img" aria-label="{what}s over time. Draw over a part to see only that." onpointerdown={pull} onpointermove={pull} onpointerup={pull}>
    <path d="M0 47.500H{width}" stroke="var(--line)" />
    {#each bars as bar (bar.column)}
      <rect x={(bar.column / STEPS) * width} y={47 - bar.h} width={Math.max(1.5, width / STEPS - 1.5)} height={bar.h} rx="1.500" fill="var(--{cooled(now - bar.at - (bins?.step ?? 0))})"><title>{when(bar.at)}: {many(bar.n, what)}</title></rect>
    {/each}
    {#if chosen}<rect x={chosen.x} width={chosen.w} height="48" class="span" />{/if}
  </svg>
</div>

<style>
  .times {
    flex: none;
    height: 48px;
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
