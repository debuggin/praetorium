<script lang="ts">
  import { data } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import Hold from './Hold.svelte'
  let { id, from = null, text }: { id: string; from?: string | null; text?: string } = $props()
  const says = $derived(text ?? data.memoryById.get(id)?.text.split('\n')[0])
</script>

{#if says}
  <Hold thing="memory:{id}" line={() => write.memory({ id, place: data.memoryById.get(id)?.place ?? 'global', text: says })}>
    <a class="row memory" {...into(`memory:${id}`)} title={says}><span class="cut">{says}</span>{#if from}<span class="small quiet">from {from}</span>{/if}<span class="id">{id}</span></a>
  </Hold>
{:else}
  <p class="row memory"><span class="code cut">{id}</span><span class="small quiet">kept elsewhere</span></p>
{/if}

<style>
  .memory {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 32px;
    padding: 0 10px;
    border-radius: 9px;
  }
  .cut {
    flex: 1;
  }
  .small {
    white-space: nowrap;
  }
</style>
