<script lang="ts">
  import { write } from '../lib/reference.ts'
  import { to } from '../lib/route.svelte.ts'
  import { within, workOf } from '../lib/work.ts'
  import Nothing from '../parts/Nothing.svelte'
  import TaskRow from '../parts/TaskRow.svelte'
  import Card from './Card.svelte'
  let { project = '' }: { project?: string } = $props()
  const next = $derived(workOf(project).filter((item) => item.state === 'open').sort((a, b) => (a.priority ?? 9) - (b.priority ?? 9) || a.waits.length - b.waits.length || (a.created ?? 0) - (b.created ?? 0)))
  const urgent = $derived(next.filter((item) => item.priority !== null && item.priority < 2))
</script>

<Card title="What comes next, by priority" number={urgent.length} needs="tasks" all={() => urgent.map(write.task)} n={urgent.length} says="open items of priority 0 or 1{within(project)}" link={{ name: 'Tasks', href: to('tasks', { project }) }}>
  {#snippet about()}of priority 0 or 1, {urgent.filter((item) => !item.waits.length).length} can start now{/snippet}
  {#each next.slice(0, 60) as item (item.id)}<TaskRow {item} bare />{:else}<Nothing kind="empty" says="Nothing is open." />{/each}
</Card>
