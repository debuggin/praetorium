<script lang="ts">
  import { onMount } from 'svelte'
  import { boards } from '../lib/boards.svelte.ts'
  import { clock } from '../lib/clock.svelte.ts'
  import { data, finished } from '../lib/data.svelte.ts'
  import { pace, startOf } from '../lib/progress.ts'
  import { endOf, workOf } from '../lib/work.ts'
  import TaskRow from '../parts/TaskRow.svelte'
  import Today from '../parts/Today.svelte'
  import Card from './Card.svelte'
  import { tab } from '../lib/store.ts'

  const work = $derived(workOf(''))
  const speed = $derived(pace(work, data.since, clock.now))
  const midnight = $derived(startOf(clock.now, 'day'))
  const usual = (mean: number) => speed.days ? `usual by now ${Math.round(mean * 10) / 10}` : 'no full day yet'

  // A visit ends when this tab leaves the board or is put away. A first visit has no earlier comparison.
  const key = 'board.lastVisit.' + boards.id
  let left = $state(Number(tab.getItem(key)))
  onMount(() => {
    const leave = () => {
      if (data.has.tasks && !data.tasksAway && !data.gone) tab.setItem(key, String(Date.now()))
    }
    const change = () => document.hidden ? leave() : (left = Number(tab.getItem(key)))
    document.addEventListener('visibilitychange', change)
    return () => {
      document.removeEventListener('visibilitychange', change)
      // Choosing a screen while the board is arranged is no leaving.
      if (!document.hidden && !boards.original) leave()
    }
  })
  const recent = $derived(work.filter((item) => finished(item) && endOf(item) >= (left || midnight)).sort((a, b) => endOf(b) - endOf(a)))
</script>

<Card title="Today" needs="tasks">
  <div class="day">
    <div class="first"><div class="totals">
      {#each [['finished', speed.done], ['opened', speed.opened]] as const as [label, hours] (label)}
        <p><span class="number">{hours.now}</span><span>{label}<span class="quiet">{usual(hours.usual)}</span></span></p>
      {/each}
    </div>
    <div class="chart"><Today hours={speed.done} days={speed.days} now={clock.now} least={48} /></div></div>
    <div class="recent">
      {#if left}<p class="quiet">{recent.length ? 'Finished since your last visit' : 'Nothing finished since your last visit'}</p>{/if}
      {#each recent as item (item.id)}<TaskRow {item} bare />{/each}
    </div>
  </div>
</Card>

<style>
  .day {
    display: grid;
    grid-template-rows: auto minmax(142px, 1fr) auto;
    gap: 4px;
    min-height: 100%;
  }
  .first { display: contents }
  .totals, .totals p {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .totals { gap: 6cqi; flex-wrap: wrap }
  .quiet { display: block; font-size: max(14px, 0.8em) }
  .number { font-size: clamp(34px, 8cqi, 56px) }
  .recent { margin-inline: -10px }
  .recent :global(.task .title) { --n: 2 !important }
  .recent p { margin-inline: 10px }
  .chart { min-width: 0; height: clamp(142px, 47cqh, 240px) }
  @container card (min-width: 700px) {
    .day { grid-template-columns: 43% minmax(0, 1fr); grid-template-rows: auto 1fr; gap: 16px }
    .recent { min-height: 0; overflow: auto; scrollbar-gutter: stable }
    .day { height: 100% }
    .chart { grid-area: 1 / 2 / 3 / 3; height: max(56px, 100cqh - 58px) }
    .totals { gap: 16px }
    .number { font-size: clamp(36px, 5cqi, 56px) }
  }
  @container card (max-height: 262px) and (max-width: 699px) {
    /* The two numbers and the graph stay to the last. Below them one row of the list is seen as long as they can be read
       beside it, and then it is reached by scrolling. */
    .day { display: block; height: 100% }
    .first { display: flex; flex-direction: column; height: min(100%, max(140px, 100% - 48px)) }
    .totals { flex: none }
    .chart { flex: 1; height: auto; min-height: 56px }
    .chart :global(.key) { display: none }
  }
  /* What explains a number gives way before the number does. */
  @container card (max-width: 330px) and (max-height: 262px) {
    .totals { flex-wrap: nowrap }
    .totals .quiet { display: none }
  }
</style>
