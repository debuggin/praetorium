<script lang="ts">
  // What was finished in each period, and as a line above it what was opened. Only the present one has colour.
  import { further, type Period } from '../lib/progress.ts'
  import { word } from '../lib/heat.ts'
  import { touch } from '../lib/phone.ts'
  import { route } from '../lib/route.svelte.ts'
  import { count, dayOf } from '../lib/words.ts'
  import Key from './Key.svelte'
  let { periods: known, step: by, since, height = 200 }: { periods: Period[]; step: 'day' | 'week'; since: number | null; height?: number } = $props()
  const id = $props.id()
  /** So many periods are shown at least; those before the known ones are hatched and hold no bar. */
  const LEAST = 14
  const blank = $derived.by(() => {
    const n = Math.max(1, LEAST - known.length)
    return Array.from({ length: n }, (_, k) => further(known[0].at, by, k - n))
  })
  const periods = $derived([...blank.map((at): Period => ({ at, opened: 0, done: 0, dropped: 0, left: 0, all: 0, whole: false })), ...known])
  const shows = (name: string) => !route.hides().has(name)
  let width = $state(600)
  const [B, T] = [24, 22]
  const most = $derived(Math.max(1, ...periods.map((period) => Math.max(period.opened, period.done + period.dropped))))
  const step = $derived(width / Math.max(1, periods.length))
  const bar = $derived(Math.min(22, Math.max(2, step * 0.46)))
  const h = (value: number) => (value / most) * (height - B - T)
  const middle = (n: number) => (n + 0.5) * step
  const every = $derived(Math.max(1, Math.ceil((touch ? 88 : 64) / step)))
  const opened = $derived(known.map((period, n) => `${n ? 'L' : 'M'}${middle(n + blank.length).toFixed(1)} ${(height - B - h(period.opened)).toFixed(1)}`).join(''))
</script>

<Key of={[[word('completed'), 'ash', 'bar', 'done'], [word('closed'), 'ash', 'hollow', 'dropped'], ['opened', 'steel', 'line', 'opened'], [since ? `before ${dayOf(since)}: not known` : 'not known', 'ash', 'hatch']]} />
<div bind:clientWidth={width}>
  <svg {width} {height} role="img" aria-label="Opened and finished in each {by}">
    <defs><pattern id="{id}-hatch" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0V7" stroke="var(--line-strong)" /></pattern></defs>
    <rect y={T} width={blank.length * step} height={height - B - T} fill="url(#{id}-hatch)" />
    <path d="M0 {height - B + 0.5}H{width}" stroke="var(--line)" />
    {#each periods as period, n (period.at)}
      {const now = $derived(n === periods.length - 1)}
      {const base = $derived(height - B)}
      {const done = $derived(shows('done') ? period.done : 0)}
      {const dropped = $derived(shows('dropped') ? period.dropped : 0)}
      {const all = $derived(done + dropped)}
      <g data-tip="{dayOf(period.at)}: {n < blank.length ? 'not known' : `${period.opened} opened, ${period.done} finished, ${period.dropped} closed`}">
        <rect x={n * step} width={step} y="0" {height} fill="transparent" />
        <rect x={middle(n) - bar / 2} y={base - h(done)} width={bar} height={h(done)} rx={Math.min(4, bar / 2)} fill="var(--{now ? 'ember' : 'ash'})" />
        {#if dropped}<rect x={middle(n) - bar / 2 + 0.5} y={base - Math.max(h(all), h(done) + 4) + 0.5} width={bar - 1} height={Math.max(3, h(dropped) - 2)} rx={Math.min(4, bar / 2)} fill="none" stroke="var(--{now ? 'ember' : 'ash'})" />{/if}
        {#if step > 30 && done}<text x={middle(n)} y={base - h(all) - 6} text-anchor="middle" class={{ now }}>{count(done)}</text>{/if}
        {#if (periods.length - 1 - n) % every === 0}<text x={now ? width : middle(n)} y={height - 5} text-anchor={now ? 'end' : touch && middle(n) < 28 ? 'start' : 'middle'} class={{ now }}>{dayOf(period.at)}</text>{/if}
      </g>
    {/each}
    {#if shows('opened')}<path d={opened} fill="none" stroke="var(--steel)" stroke-width="1.500" stroke-linejoin="round" pointer-events="none" />
    {#if step > 14}{#each known as period, n (period.at)}<circle cx={middle(n + blank.length)} cy={height - B - h(period.opened)} r="2.500" fill="var(--steel)" pointer-events="none" />{/each}{/if}{/if}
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
