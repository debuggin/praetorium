<script lang="ts">
  import { question, urgent } from '../lib/board.ts'
  import { data, holderOf, titleOf, type Item } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { into, route } from '../lib/route.svelte.ts'
  import { steady } from '../lib/steady.svelte.ts'
  import { workOf } from '../lib/work.ts'
  import Glyph from '../parts/Glyph.svelte'
  import Hold from '../parts/Hold.svelte'
  import TaskRow from '../parts/TaskRow.svelte'
  import Card from './Card.svelte'

  const all = $derived(workOf(''))
  const ready = $derived(all.filter((item) => item.state === 'open' && !item.waits.length).sort(urgent))
  const claimed = $derived(all.filter((item) => item.state === 'claimed').sort(urgent))
  const list = steady(() => [...ready, ...claimed], (one) => one.id)
  function reason(item: Item) {
    if (item.waits.length) return 'Waits for ' + item.waits.map((id) => data.byId.get(id)?.title ?? id).join(', ')
    const agent = data.liveById.get(holderOf(item) ?? '')
    if (agent) return titleOf(agent) + (question(agent) ? ' · waits for you' : agent.turn === 'done' ? ' · ended its turn' : '')
    return data.claims.find((claim) => claim.id === item.id)?.state === 'ended' ? 'Agent ended' : item.project
  }
</script>

<Card title="Next" needs="tasks" {list}>
  {#each [['open', 'Ready to start', ready], ['claimed', 'Claimed', claimed]] as const as [state, title, items] (state)}
    <button class="switch" aria-expanded={!route.hides().has(state)} onclick={() => route.flip(state)}>
      <span class="number">{items.length}</span>{title}
    </button>
    {#if !route.hides().has(state)}
      {#each list.all.filter((item) => item.state === state && data.byId.get(item.id) === item) as item (item.id)}
        {#if state === 'open'}<TaskRow {item} bare />
        {:else}
          <Hold thing="task:{item.id}" line={() => write.task(item)}>
            <a class="row claimed" {...into(`task:${item.id}`)}>
              <Glyph state="claimed" /><span class="priority">{item.priority ?? ''}</span>
              <span>{item.title}<span class="why">{reason(item)}</span></span>
            </a>
          </Hold>
        {/if}
      {/each}
    {/if}
  {/each}
</Card>

<style>
  .switch {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 50px;
    padding: 4px 0;
    color: var(--ink-2);
  }
  .switch:not(:first-child) { margin-top: 16px }
  .switch[aria-expanded='false'] { text-decoration: line-through }
  .number { font-size: clamp(32px, 8cqh, 54px); color: var(--ink) }
  .claimed {
    display: grid;
    grid-template-columns: 12px 9px minmax(0, 1fr);
    gap: 9px;
    padding: 10px;
    border-radius: var(--radius-in);
  }
  .claimed :global(svg) { margin-top: 6px }
  .priority { font-size: 0.8em; padding-top: 2px }
  .why {
    display: block;
    margin-top: 3px;
    font-size: 0.87em;
    color: var(--ink-3);
  }
  @container card (max-height: 540px) {
    .switch { min-height: 44px; padding: 0 }
    .switch:not(:first-child) { margin-top: 6px }
    .claimed { padding-block: 6px }
    .priority, .why { font-size: 14px }
  }
</style>
