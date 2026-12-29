<script lang="ts">
  import { question, urgent } from '../lib/board.ts'
  import { data, holderOf, titleOf, type Item } from '../lib/data.svelte.ts'
  import { word } from '../lib/heat.ts'
  import { write } from '../lib/reference.ts'
  import { into, route, to } from '../lib/route.svelte.ts'
  import { steady } from '../lib/steady.svelte.ts'
  import { workOf } from '../lib/work.ts'
  import Glyph from '../parts/Glyph.svelte'
  import Hold from '../parts/Hold.svelte'
  import TaskRow from '../parts/TaskRow.svelte'
  import Card from './Card.svelte'

  const all = $derived(workOf(''))
  const ready = $derived(all.filter((item) => item.state === 'open' && !item.waits.length).sort(urgent))
  const claimed = $derived(all.filter((item) => item.state === 'claimed').sort(urgent))
  let room = $state(0)
  // Allow two lines per title and a third for the reason. Keep both totals in view.
  const open = $derived(!route.hides().has('open'))
  const held = $derived(!route.hides().has('claimed'))
  const compact = $derived(room < 490)
  const space = $derived(room - (compact ? 98 : 144))
  const line = $derived(compact ? 53 : 74)
  const why = $derived(compact ? 76 : 105)
  // A short list of single-line rows can fit in full.
  const fits = $derived((ready.length * 49 + claimed.length * 76) <= space)
  const first = $derived.by(() => {
    if (fits && open) return ready.length
    if (!open) return 0
    const reserve = held ? Math.min(claimed.length, Math.max(1, Math.floor(space * 0.48 / why))) : 0
    return Math.min(ready.length, Math.max(1, Math.floor((space - why * reserve) / line)))
  })
  const working = $derived(!held ? 0 : fits ? claimed.length : Math.max(1, Math.floor((space - first * line) / why)))
  const list = steady(() => [...ready.slice(0, first), ...claimed.slice(0, working)], (one) => one.id, () => [first, working])
  const tasks = (state: string) => to('tasks', { project: 'all', hide: (state === 'open' ? 'claimed' : 'open') + ',waiting,finished,closed' })
  function reason(item: Item) {
    if (item.waits.length) return 'Blocked by ' + item.waits.map((id) => data.byId.get(id)?.title ?? id).join(', ')
    const agent = data.liveById.get(holderOf(item) ?? '')
    if (agent) return titleOf(agent) + (question(agent) ? ' · waits for you' : agent.turn === 'done' ? ' · ended its turn' : '')
    return data.claims.find((claim) => claim.id === item.id)?.state === 'ended' ? 'Agent ended' : item.project
  }
</script>

<Card title="Next" needs="tasks" {list}>
  <div class={['portion', { compact }]} bind:clientHeight={room}>
  {#each [['open', ready], ['claimed', claimed]] as const as [state, items] (state)}
    <div class="group">
    <button class="switch" aria-expanded={!route.hides().has(state)} onclick={() => route.flip(state)}>
      <span class="number">{items.length}</span>{word(state)}
      <svg width="12" height="8" viewBox="0 0 12 8" aria-hidden="true"><path d={route.hides().has(state) ? 'M1.500 1.500 6 6l4.500-4.500' : 'M1.500 6 6 1.500 10.500 6'} /></svg>
    </button>
    {#if items.length > (state === 'open' ? first : working)}
      <a class="pill push" href={tasks(state)} aria-label="All {items.length} {word(state)} in Tasks">Tasks</a>
    {/if}
    </div>
    {#if !route.hides().has(state)}
      {#each list.all.filter((item) => item.state === state && data.byId.get(item.id) === item) as item (item.id)}
        {#if state === 'open'}<TaskRow {item} bare />
        {:else}
          <Hold thing="task:{item.id}" line={() => write.task(item)}>
            <a class="row claimed" {...into(`task:${item.id}`)}>
              <Glyph state="claimed" /><span class="priority">{item.priority ?? ''}</span>
              <span><span class="lines">{item.title}</span><span class="why lines">{reason(item)}</span></span>
            </a>
          </Hold>
        {/if}
      {/each}
    {/if}
  {/each}
  </div>
</Card>

<style>
  .portion { height: 100% }
  .portion :global(.hold) { margin-inline: -10px }
  .portion :global(.task .title) { --n: 2 !important }
  .group { display: flex; align-items: center; gap: 6px }
  .group a { font-size: 15px; height: 44px }
  .switch {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 50px;
    padding: 4px 0;
    color: var(--ink-2);
  }
  .switch svg { fill: none; stroke: var(--ink-3); stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round }
  .group:not(:first-child) { margin-top: 16px }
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
    --n: 1;
    margin-top: 3px;
    font-size: 0.87em;
    color: var(--ink-3);
  }
  .compact { font-size: 16px }
  .compact .switch { min-height: 44px; padding: 0 }
  .compact .group:not(:first-child) { margin-top: 6px }
  .compact .claimed { padding-block: 5px }
  .compact :global(.task) { padding-block: 4px }
  .compact .priority, .compact .why { font-size: 14px }
</style>
