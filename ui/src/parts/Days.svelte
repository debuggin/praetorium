<script lang="ts" module>
  /** Light, middle and dark, so that they are told apart by more than their hue. */
  export const COLOURS = { output: 'ink', uncached: 'ember', cached: 'line-strong' }
</script>

<script lang="ts">
  // The tokens of each day, one bar with a part for each kind, on a logarithmic scale: there the small ones are seen beside
  // the large. A part ends where the sum of all up to it lies on the scale. The legend says which are shown. A click on a day narrows the lists to it; the days that the lists speak of are
  // brighter.
  import { route } from '../lib/route.svelte.ts'
  import { large, sums, tens, THREE, type Three } from '../lib/usage.ts'
  import { dayOf } from '../lib/words.ts'
  type Day = { at: number; of: Three; says: string }
  let { days, since, until, first, pick, height = 170 }: { days: Day[]; since: number; until: number; /** Since when records are there. */ first: number | null; pick: (at: number) => void; height?: number } = $props()
  const id = $props.id()
  let width = $state(600)
  const [B, T, L] = [22, 8, 52]
  const hidden = $derived(route.hides())
  const shown = $derived(THREE.filter((part) => !hidden.has(part)))
  const bars = $derived(days.map((day) => ({ ...day, ends: sums(shown.map((part) => day.of[part])) })))
  const all = $derived(bars.flatMap(({ ends }) => ends))
  const ticks = $derived(tens(all))
  const low = $derived(Math.log10(ticks[0] ?? 1))
  const range = $derived(Math.max(1, Math.log10(Math.max(1, ...all)) - low))
  const h = (value: number) => (value > 0 ? ((Math.log10(value) - low) / range) * (height - B - T) : 0)
  /** Not every line has room for its name. */
  const named = $derived(Math.max(1, Math.ceil((14 * range) / (height - B - T))))
  const said = (tick: number) => `${large(tick).value} ${large(tick).short}`
  const step = $derived((width - L) / Math.max(1, days.length))
  const bar = $derived(Math.min(24, Math.max(3, step * 0.5)))
  const round = $derived(Math.min(4, bar / 2))
  const every = $derived(Math.max(1, Math.ceil(64 / step)))
  const unknown = $derived(first === null ? days.length : days.filter((day) => day.at < first - 86_400_000).length)
</script>

<div bind:clientWidth={width} class="days">
  <svg {width} {height} aria-label="Tokens by day" role="group">
    <defs><pattern id="{id}-hatch" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0V7" stroke="var(--line)" /></pattern></defs>
    {#if unknown}<rect x={L} y={T} width={unknown * step} height={height - B - T} fill="url(#{id}-hatch)" />{/if}
    <path d="M{L} {height - B + 0.5}H{width}" stroke="var(--line)" />
    {#each ticks as tick, n (tick)}
      <path d="M{L} {height - B - h(tick) + 0.5}H{width}" stroke="var(--line)" />
      {#if n % named === 0}<text x={L - 8} y={height - B - h(tick) + 4} text-anchor="end">{said(tick)}</text>{/if}
    {/each}
    {#each bars as day, n (day.at)}
      {const today = $derived(n === days.length - 1)}
      {const within = $derived(day.at >= since && day.at < until)}
      {const middle = $derived(L + (n + 0.5) * step)}
      {const any = $derived(THREE.some((part) => day.of[part] > 0))}
      <g role="button" tabindex={any ? 0 : -1} aria-label="{dayOf(day.at)}: {day.says}" aria-pressed={within && until - since < 90_000_000} data-tip="{dayOf(day.at)}: {day.says}" class={{ within, today }}
        onclick={() => any && pick(day.at)} onkeydown={(event) => (event.key === 'Enter' || event.key === ' ') && (event.preventDefault(), pick(day.at))}>
        <rect x={L + n * step} width={step} y="0" {height} fill="transparent" />
        {#each shown as part, k (part)}
          {const under = $derived(h(day.ends[k - 1] ?? 0))}
          {const top = $derived(h(day.ends[k]) > 0 && day.ends[k] === day.ends.at(-1) ? round : 0)}
          <rect class="bar" x={middle - bar / 2} width={bar} y={T} height={height - B - T} fill="var(--{COLOURS[part]})" style:clip-path="inset({height - B - T - h(day.ends[k])}px 0 {under}px 0 round {top}px {top}px 0 0)" />
        {/each}
        {#if (days.length - 1 - n) % every === 0}<text x={today ? width : middle} y={height - 5} text-anchor={today ? 'end' : 'middle'}>{dayOf(day.at)}</text>{/if}
      </g>
    {/each}
  </svg>
</div>

<style>
  svg {
    display: block;
  }
  g {
    cursor: pointer;
  }
  .bar {
    opacity: 0.45;
    transition:
      clip-path var(--travel) var(--ease),
      opacity var(--travel) var(--ease);
  }
  .within .bar,
  g:hover .bar {
    opacity: 1;
  }
</style>
