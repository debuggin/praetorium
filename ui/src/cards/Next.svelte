<script lang="ts">
  import { write } from '../lib/reference.ts'
  import { steady } from '../lib/steady.svelte.ts'
  import { to } from '../lib/route.svelte.ts'
  import { within, workOf } from '../lib/work.ts'
  import Nothing from '../parts/Nothing.svelte'
  import TaskRow from '../parts/TaskRow.svelte'
  import Card from './Card.svelte'
  let { project = '' }: { project?: string } = $props()
  const next = $derived(workOf(project).filter((item) => item.state === 'open').sort((a, b) => (a.priority ?? 9) - (b.priority ?? 9) || a.waits.length - b.waits.length || (a.created ?? 0) - (b.created ?? 0)))
  const list = steady(() => next, (item) => item.id, () => project)
  const urgent = $derived(next.filter((item) => item.priority !== null && item.priority < 2))
</script>

<Card pin="list:next" {list} title="Starting next, ordered by priority" number={urgent.length} needs="tasks" all={() => urgent.map(write.task)} n={urgent.length} says="items of priority 0 or 1 that are left{within(project)}" link={{ name: 'Tasks', href: to('tasks', { project }) }}>
  {#snippet about()}of priority 0 or 1, {urgent.filter((item) => !item.waits.length).length} ready{/snippet}
  {#each list.all.slice(0, 60) as item (item.id)}<TaskRow {item} bare />{:else}<Nothing kind="empty" says="Nothing is left." />{/each}
</Card>
