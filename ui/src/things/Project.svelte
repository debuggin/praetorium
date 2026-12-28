<script lang="ts">
  import { data, finished } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { to } from '../lib/route.svelte.ts'
  import { count, dayOf, many } from '../lib/words.ts'
  import Head from '../parts/Head.svelte'
  import TaskRow from '../parts/TaskRow.svelte'
  let { id }: { id: string } = $props()
  const items = $derived(data.tasks.filter((item) => item.project === id))
  const work = $derived(items.filter((item) => item.kind !== 'epic'))
  const epics = $derived(items.filter((item) => item.kind === 'epic' && !item.place))
  const memories = $derived(data.memories.filter((memory) => memory.place === id).length)
  const ways = $derived([
    { name: 'Its tasks', href: to('tasks', { project: id }) },
    { name: 'Progress', href: to('progress', { project: id }) },
    { name: 'In the graph', href: to('graph', { project: id }) },
    ...(memories ? [{ name: many(memories, 'memory', 'memories'), href: to('memories', { place: id }) }] : []),
  ])
</script>

<Head line={() => write.project(id)} id="project" title={id} {ways}>
  {#snippet facts()}{count(work.filter((item) => !finished(item)).length)} left{data.since ? `, ${count(work.filter(finished).length)} finished since ${dayOf(data.since)}` : ''}{/snippet}
</Head>
<h2>Its epics</h2>
<div class="rows">{#each epics as item (item.id)}<TaskRow {item} />{:else}<p class="quiet none">None yet.</p>{/each}</div>

<style>
  .none {
    padding: 0 12px;
  }
</style>
