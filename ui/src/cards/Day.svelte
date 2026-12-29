<script lang="ts">
  import { clock } from '../lib/clock.svelte.ts'
  import { data } from '../lib/data.svelte.ts'
  import { pace } from '../lib/progress.ts'
  import { to } from '../lib/route.svelte.ts'
  import { capital } from '../lib/words.ts'
  import { workOf } from '../lib/work.ts'
  import Today from '../parts/Today.svelte'
  import Card from './Card.svelte'

  const work = $derived(workOf(''))
  const speed = $derived(pace(work, data.since, clock.now))
  const usual = (mean: number) => speed.days ? `Usual by now ${Math.round(mean * 10) / 10}` : 'No full day yet'
</script>

<Card title="Today" needs="tasks">
  <div class="day">
    <div class="totals">
      {#each [['finished', speed.done], ['opened', speed.opened]] as const as [label, hours] (label)}
        <a href={to('tasks', { project: 'all', today: label })} aria-label="{hours.now} {label} today, in Tasks"><span class="number">{hours.now}</span><span>{capital(label)}<svg width="8" height="12" viewBox="0 0 8 12" aria-hidden="true"><path d="M1.500 1.500 6 6l-4.500 4.500" /></svg><span class="quiet">{usual(hours.usual)}</span></span></a>
      {/each}
    </div>
    <div class="chart"><Today hours={speed.done} days={speed.days} now={clock.now} least={48} /></div>
  </div>
</Card>

<style>
  /* The graph has all the room that the two numbers leave. */
  .day {
    display: flex;
    flex-direction: column;
    gap: 16px;
    height: 100%;
  }
  .totals, .totals a {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .totals { flex: none; gap: 6cqi; flex-wrap: wrap }
  .totals a { position: relative }
  /* As high as a finger needs, however low the number. */
  .totals a::after { content: ''; position: absolute; inset: 0 0 min(0px, 100% - 44px) }
  .totals svg { margin-left: 8px; fill: none; stroke: var(--ink-3); stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round }
  .totals a:hover svg { stroke: var(--ink) }
  .quiet { display: block; font-size: max(14px, 0.8em) }
  .number { font-size: clamp(34px, 8cqi, 56px) }
  .chart { flex: 1; min-width: 0; min-height: 142px }
  @container card (min-width: 700px) {
    .totals { gap: 16px }
    .number { font-size: clamp(36px, 5cqi, 56px) }
  }
  @container card (min-width: 700px) and (max-height: 400px) {
    /* A low card has room for the graph beside the numbers, and not below them. */
    .day { flex-direction: row }
    .totals { flex: 0 0 43%; align-self: flex-start }
    .chart { min-height: 56px }
  }
  @container card (max-height: 262px) and (max-width: 699px) {
    /* The two numbers and the graph stay to the last. */
    .day { gap: 8px }
    .chart { min-height: 56px }
    .chart :global(.key) { display: none }
  }
  /* What explains a number gives way before the number does. */
  @container card (max-width: 330px) and (max-height: 262px) {
    .totals { flex-wrap: nowrap }
    .totals .quiet { display: none }
  }
</style>
