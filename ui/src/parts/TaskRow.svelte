<script lang="ts">
  import { data, stage, type Item } from '../lib/data.svelte.ts'
  import { into } from '../lib/route.svelte.ts'
  import { priorities } from '../lib/words.ts'
  import Glyph from './Glyph.svelte'
  /** `bare` leaves out what the place already says: the state in a column, the id in a narrow list. */
  let { item, glyph = true, bare = false }: { item: Item; glyph?: boolean; bare?: boolean } = $props()
  const waits = $derived(item.waits.length)
</script>

<a class="row task" {...into(`task:${item.id}`)} data-move="task:{item.id}">
  {#if glyph}<Glyph state={stage(item)} />{/if}
  <i class={{ hot: item.priority !== null && item.priority < 2 }} title={item.priority === null ? undefined : `Priority ${item.priority}: ${priorities[item.priority]}`}>{item.priority ?? ''}</i>
  <span class="cut title" title={item.title}>{item.title}</span>
  {#if !bare}
    {#if item.kind !== 'task'}<span class="small quiet">{item.kind}</span>{/if}
    {#if data.held.get(item.id)}<span class="small quiet">holds {data.held.get(item.id)!.length}</span>{/if}
    {#if waits}<span class="small quiet" title="Waits for {item.waits.join(', ')}">waits for {waits}</span>{/if}
    <span class="id">{item.id}</span>
  {/if}
</a>

<style>
  .task {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 32px;
    padding: 0 10px;
    border-radius: 9px;
    content-visibility: auto;
    contain-intrinsic-height: 32px;
  }
  .title {
    flex: 1;
  }
  i {
    flex: 0 0 9px;
    font-style: normal;
    font-size: 12px;
    text-align: center;
    color: var(--ink-3);
  }
  .hot {
    color: var(--ink);
    font-weight: 600;
  }
  .small {
    white-space: nowrap;
  }
</style>
