<script lang="ts">
  import { data, stage, type Item } from '../lib/data.svelte.ts'
  import { priorities } from '../lib/words.ts'
  import Chip from './Chip.svelte'
  let { item, href, on = false, chip = false }: { item: Item; href: string; on?: boolean; chip?: boolean } = $props()
  const waits = $derived(item.waits.length)
</script>

<a class="row" {href} aria-current={on || undefined} data-row>
  <i class:hot={item.priority !== null && item.priority < 2} title={item.priority === null ? undefined : priorities[item.priority]}>{item.priority ?? ''}</i>
  <span class="cut title">{item.title}</span>
  {#if item.kind !== 'task'}<span class="small quiet">{item.kind}</span>{/if}
  {#if data.held.get(item.id)}<span class="small quiet">{data.held.get(item.id)!.length}</span>{/if}
  {#if waits}<span class="small quiet" title="Waits for {item.waits.join(', ')}">waits for {waits}</span>{/if}
  {#if chip}<Chip state={stage(item)} />{/if}
  <span class="id">{item.id}</span>
</a>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 9px;
    height: 32px;
    padding: 0 10px 0 5px;
    border-radius: 9px;
    content-visibility: auto;
    contain-intrinsic-height: 32px;
  }
  .row:hover {
    background: var(--raised);
  }
  .row[aria-current] {
    background: color-mix(in srgb, var(--wool) 22%, transparent);
  }
  .title {
    flex: 1;
  }
  i {
    flex: 0 0 20px;
    font-style: normal;
    font-size: 12px;
    text-align: center;
    color: var(--ink-3);
  }
  .hot {
    color: var(--ember);
    font-weight: 600;
  }
  .small {
    white-space: nowrap;
  }
</style>
