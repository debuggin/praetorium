<script lang="ts">
  import { clock } from '../lib/clock.svelte.ts'
  import { data } from '../lib/data.svelte.ts'
  import { pace } from '../lib/progress.ts'
  import { to } from '../lib/route.svelte.ts'
  import { dayOf } from '../lib/words.ts'
  import { workOf } from '../lib/work.ts'
  import Num from '../parts/Num.svelte'
  import Today from '../parts/Today.svelte'
  import Card from './Card.svelte'
  let { project = '' }: { project?: string } = $props()
  const speed = $derived(pace(workOf(project), data.since, clock.now))
  const usual = (n: number) => (n >= 10 ? Math.round(n) : Math.round(n * 10) / 10)
</script>

<Card pin="chart:speed" title="Today beside a usual day" needs="tasks" link={{ name: 'Progress', href: to('progress', { project }) }}>
  {#snippet numbers()}
    <span class="number" style:color="var(--ember)"><Num of={speed.done.now} /></span>
    <span class="quiet">finished{#if speed.days}, usual by now {usual(speed.done.usual)}{/if}<br />
      <span style:color="var(--steel)">{speed.opened.now}</span> opened{#if speed.days}, usual by now {usual(speed.opened.usual)}
      {:else}<span data-tip="Pensum tells of finished items since {data.since ? dayOf(data.since) : 'today'}, and no whole day has gone by since"> · No full day yet</span>{/if}
    </span>
  {/snippet}
  <Today {speed} now={clock.now} />
</Card>
