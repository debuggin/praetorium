<script lang="ts">
  import type { Snippet } from 'svelte'
  import { data, stage, type Item } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import { priorities } from '../lib/words.ts'
  import Glyph from './Glyph.svelte'
  import Hold from './Hold.svelte'
  /** `bare` leaves out what the place already says: the state in a column, the id in a narrow list. */
  let { item, glyph = true, bare = false, more }: { item: Item; glyph?: boolean; bare?: boolean; more?: Snippet } = $props()
  const waits = $derived(item.waits.length)
</script>

<Hold thing="task:{item.id}" line={() => write.task(item)}>
  <a class="row task" {...into(`task:${item.id}`)}>
    {#if glyph}<Glyph state={stage(item)} />{/if}
    <i class={{ hot: item.priority !== null && item.priority < 2 }} data-tip={item.priority === null ? undefined : `Priority ${item.priority}: ${priorities[item.priority]}`}>{item.priority ?? ''}</i>
    <span class="lines title">{item.title}</span>
    {#if !bare}
      {#if item.kind !== 'task'}<span class="small quiet">{item.kind}</span>{/if}
      {#if data.held.get(item.id)}<span class="small quiet">holds {data.held.get(item.id)!.length}</span>{/if}
    {/if}
    {#if waits}<span class="small quiet" data-tip={item.waits.map((id) => `Waits for ${id} ${data.byId.get(id)?.title ?? ''}`).join('\n')}>waits for {waits === 1 ? item.waits[0] : waits}</span>{/if}
    {@render more?.()}
    {#if !bare}<span class="id">{item.id}</span>{/if}
  </a>
</Hold>

<style>
  .task {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 32px;
    padding: 4px 12px;
    border-radius: var(--radius-in);
    content-visibility: auto;
    contain-intrinsic-height: auto 32px;
  }
  .title {
    flex: 1;
  }
  i {
    flex: 0 0 9px;
    font-style: normal;
    font-size: 12.5px;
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
  /* The glyph and the number stand at the first line of a title that takes several. */
  .task > :global(svg) {
    align-self: flex-start;
    margin-top: 4px;
  }
  i {
    align-self: flex-start;
    line-height: 19px;
  }
  /* In a narrow place a title takes the lines it needs, and what it waits for stands below it. */
  @container list (max-width: 300px) {
    .task {
      flex-wrap: wrap;
      gap: 0 8px;
      padding-block: 6px;
      contain-intrinsic-height: auto 50px;
    }
    .title {
      flex: 1 0 60%;
      --n: 8;
    }
    .small {
      flex-basis: 100%;
      padding-left: 17px;
    }
  }
</style>
