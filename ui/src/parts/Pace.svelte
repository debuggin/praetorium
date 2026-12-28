<script lang="ts">
  // What was finished in each period, and as a line above it what was opened. Only the present one has colour.
  import type { Period } from '../lib/progress.ts'
  import { count, dayOf } from '../lib/words.ts'
  import Key from './Key.svelte'
  let { periods, height = 200 }: { periods: Period[]; height?: number } = $props()
  let width = $state(600)
  const [B, T] = [24, 22]
  const most = $derived(Math.max(1, ...periods.map((period) => Math.max(period.opened, period.done + period.dropped))))
  const step = $derived(width / Math.max(1, periods.length))
  const bar = $derived(Math.min(22, Math.max(2, step * 0.46)))
  const h = (value: number) => (value / most) * (height - B - T)
  const middle = (n: number) => (n + 0.5) * step
  const every = $derived(Math.max(1, Math.ceil(64 / step)))
  const opened = $derived(periods.map((period, n) => `${n ? 'L' : 'M'}${middle(n).toFixed(1)} ${(height - B - h(period.opened)).toFixed(1)}`).join(''))
</script>

<Key of={[['done', 'ash', 'bar'], ['closed as not needed', 'ash', 'hollow'], ['opened', 'steel', 'line']]} />
<div bind:clientWidth={width}>
  <svg {width} {height} role="img" aria-label="Opened and finished in each period">
    <path d="M0 {height - B + 0.5}H{width}" stroke="var(--line)" />
    {#each periods as period, n (period.at)}
      {const now = $derived(n === periods.length - 1)}
      {const base = $derived(height - B)}
      {const all = $derived(period.done + period.dropped)}
      <g>
        <title>{dayOf(period.at)}: {period.opened} opened, {period.done} done, {period.dropped} closed as not needed</title>
        <rect x={n * step} width={step} y="0" {height} fill="transparent" />
        <rect x={middle(n) - bar / 2} y={base - h(period.done)} width={bar} height={h(period.done)} rx={Math.min(4, bar / 2)} fill="var(--{now ? 'ember' : 'ash'})" />
        {#if period.dropped}<rect x={middle(n) - bar / 2 + 0.5} y={base - Math.max(h(all), h(period.done) + 4) + 0.5} width={bar - 1} height={Math.max(3, h(period.dropped) - 2)} rx={Math.min(4, bar / 2)} fill="none" stroke="var(--{now ? 'ember' : 'ash'})" />{/if}
        {#if step > 30 && all}<text x={middle(n)} y={base - h(all) - 6} text-anchor="middle" class={{ now }}>{count(all)}</text>{/if}
        {#if (periods.length - 1 - n) % every === 0}<text x={now ? width : middle(n)} y={height - 5} text-anchor={now ? 'end' : 'middle'} class={{ now }}>{dayOf(period.at)}</text>{/if}
      </g>
    {/each}
    <path d={opened} fill="none" stroke="var(--steel)" stroke-width="1.500" stroke-linejoin="round" pointer-events="none" />
    {#if step > 14}{#each periods as period, n (period.at)}<circle cx={middle(n)} cy={height - B - h(period.opened)} r="2.500" fill="var(--steel)" pointer-events="none" />{/each}{/if}
  </svg>
</div>

<style>
  svg {
    display: block;
  }
  .now {
    fill: var(--ink);
  }
</style>
