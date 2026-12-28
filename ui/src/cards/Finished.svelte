<script lang="ts">
  import { clock } from '../lib/clock.svelte.ts'
  import { finished } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { steady } from '../lib/steady.svelte.ts'
  import { endOf, within, workOf } from '../lib/work.ts'
  import Nothing from '../parts/Nothing.svelte'
  import TaskRow from '../parts/TaskRow.svelte'
  import Card from './Card.svelte'
  let { project = '' }: { project?: string } = $props()
  const midnight = $derived(new Date(clock.now).setHours(0, 0, 0, 0))
  const today = $derived(workOf(project).filter((item) => finished(item) && endOf(item) >= midnight).sort((a, b) => endOf(b) - endOf(a)))
  const list = steady(() => today, (item) => item.id, () => project)
</script>

<Card pin="list:finished" {list} title="Finished today" needs="tasks" all={() => today.map(write.task)} n={today.length} says="items finished today{within(project)}">
  {#each list.all as item (item.id)}<TaskRow {item} bare />{:else}<Nothing kind="empty" says="Nothing is finished yet today." />{/each}
</Card>
