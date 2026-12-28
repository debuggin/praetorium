<script lang="ts">
  import { clock } from '../lib/clock.svelte.ts'
  import { data, finished } from '../lib/data.svelte.ts'
  import { burnDown } from '../lib/progress.ts'
  import { count, dayOf } from '../lib/words.ts'
  import { workOf } from '../lib/work.ts'
  import Course from '../parts/Course.svelte'
  import Card from './Card.svelte'
  let { project = '' }: { project?: string } = $props()
  const work = $derived(workOf(project))
  const periods = $derived(burnDown(work, 'day', data.since, clock.now))
  let height = $state(150)
</script>

<Card title="Remaining work{project ? ` in ${project}` : ', in all projects'}" number={work.filter((item) => !finished(item)).length} needs="tasks">
  {#snippet about()}{count(work.filter(finished).length)} finished{data.since ? ` since ${dayOf(data.since)}` : ''}{/snippet}
  <div class="fill" bind:clientHeight={height}>{#if periods.length > 1}<Course {periods} since={data.since} height={Math.max(90, height - 32)} />{/if}</div>
</Card>

<style>
  .fill {
    height: 100%;
    overflow: hidden;
  }
</style>
