<script lang="ts">
  import { clock } from '../lib/clock.svelte.ts'
  import { data } from '../lib/data.svelte.ts'
  import { pace } from '../lib/progress.ts'
  import { to } from '../lib/route.svelte.ts'
  import { dayOf } from '../lib/words.ts'
  import { workOf } from '../lib/work.ts'
  import Today from '../parts/Today.svelte'
  import Card from './Card.svelte'
  let { project = '' }: { project?: string } = $props()
  const speed = $derived(pace(workOf(project), data.since, clock.now))
  const usual = (n: number) => (n >= 10 ? Math.round(n) : Math.round(n * 10) / 10)
</script>

<Card title="Today compared to a usual day" number={speed.done.now} needs="tasks" link={{ name: 'Progress', href: to('progress', { project }) }}>
  {#snippet about()}
    {#if speed.days}finished; usual by this hour: {usual(speed.done.usual)}<br />{speed.opened.now} opened; usual: {usual(speed.opened.usual)}
    {:else}finished, {speed.opened.now} opened<br /><span data-tip="Finished items are recorded since {data.since ? dayOf(data.since) : 'today'}; a full day is needed first">no usual day to compare to yet</span>{/if}
  {/snippet}
  <Today hours={speed.done} days={speed.days} now={clock.now} />
</Card>
