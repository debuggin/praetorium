<script lang="ts">
  import { data } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import Hold from './Hold.svelte'
  let { id, text }: { id: string; text?: string } = $props()
  const says = $derived(text ?? data.memoryById.get(id)?.text.split('\n')[0])
</script>

{#if says}
  <Hold thing="memory:{id}" line={() => write.memory({ id, place: data.memoryById.get(id)?.place ?? 'global', text: says })}>
    <a class="row memory" {...into(`memory:${id}`)}><span class="lines">{says}</span><span class="id">{id}</span></a>
  </Hold>
{:else}
  <p class="row memory"><span class="code cut">{id}</span><span class="small quiet">kept elsewhere</span></p>
{/if}

<style>
  .memory {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 32px;
    padding: 4px 12px;
    border-radius: var(--radius-in);
  }
  .lines,
  .cut {
    flex: 1;
  }
  .small {
    white-space: nowrap;
  }
</style>
