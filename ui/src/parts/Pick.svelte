<script lang="ts">
  // Chooses the project, for all views that show one. The first choice is the one with the most items.
  import { data } from '../lib/data.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import { count } from '../lib/words.ts'
  let { all = false }: { all?: boolean } = $props()
  const sizes = $derived(Map.groupBy(data.tasks, (item) => item.project))
</script>

{#if data.projects.length}
  <select class="field" aria-label="Project" value={route.ask('project')} onchange={(event) => route.set({ project: event.currentTarget.value, epic: '' })}>
    {#if all}<option value="">All projects</option>{/if}
    {#each data.projects as project (project)}<option value={project}>{project} ({count(sizes.get(project)?.length ?? 0)})</option>{/each}
  </select>
{/if}
