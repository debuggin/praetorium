<script lang="ts">
  import { data, type Call, type Memory } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { to } from '../lib/route.svelte.ts'
  import { thing } from '../lib/things.svelte.ts'
  import { many, when } from '../lib/words.ts'
  import CallRow from '../parts/CallRow.svelte'
  import Copy from '../parts/Copy.svelte'
  import Glyph from '../parts/Glyph.svelte'
  import Head from '../parts/Head.svelte'
  import MemoryLink from '../parts/MemoryLink.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Rich from '../parts/Rich.svelte'
  import TaskRow from '../parts/TaskRow.svelte'

  type Whole = { memory: Memory; created: string; source: string | null; links: Memory[]; gone: string | null; newer: string | null; history: { at: string; what: string; old_text: string | null }[] }
  let { id }: { id: string } = $props()
  const known = $derived(data.memoryById.get(id))
  const whole = thing<Whole>(() => `memory/${encodeURIComponent(id)}`, () => ({}), () => known)
  const calls = thing<{ calls: Call[]; total: number }>(() => 'calls', () => ({ q: id, tool: 'tabula' }), () => data.calls)
  const text = $derived(whole.is?.memory.text ?? known?.text ?? '')
  const place = $derived(known?.place ?? whole.is?.memory.place ?? '')
  const resting = $derived(data.resting.get(id) ?? [])
  // Tabula does not say who changed a memory, but the calls do.
  const changes = $derived((calls.is?.calls ?? []).filter((call) => !['recall', 'read', 'list'].includes(call.name) && call.outcome === 'answered').slice(0, 6))
  const ways = $derived([
    { name: 'In the graph', href: to('graph', { by: 'memories' }, [`memory:${id}`]) },
    { name: 'Its objects', href: to('objects', { from: `memory:${id}` }) },
    ...(calls.is?.total ? [{ name: many(calls.is.total, 'call'), href: to('history', { q: id, tool: 'tabula' }) }] : []),
  ])
</script>

{#if whole.wrong && !known}
  <Nothing kind="failed" says={whole.wrong} />
{:else}
  <Head line={() => write.memory({ id, place, text })} {id} title={place === 'global' ? 'Memory for all projects' : `Memory of ${place}`} {ways} />
  {#if whole.is?.gone}
    <p class="bar gone"><Glyph state="closed" /><span>It holds no more: <Rich text={whole.is.gone} /></span></p>
    {#if whole.is.newer}<h2>What holds instead</h2><div class="rows newer"><MemoryLink id={whole.is.newer} /></div>{/if}
  {/if}
  <p class="says"><Rich {text} /></p>
  <p class="small quiet">{#if whole.is}Saved {when(Date.parse(whole.is.created))}{whole.is.source ? `, from: ${whole.is.source}` : ''}{:else}&nbsp;{/if}</p>
  {#if resting.length}<h2 class="copies">{many(resting.length, 'item')} {resting.length === 1 ? 'rests' : 'rest'} on it<Copy all={() => resting.map(write.task)} n={resting.length} says="items resting on {id}" /></h2><div class="rows">{#each resting as item (item.id)}<TaskRow {item} />{/each}</div>{/if}
  {#if whole.is?.links.length}<h2>Linked to</h2><div class="rows">{#each whole.is.links as other (other.id)}<MemoryLink id={other.id} text={other.text} />{/each}</div>{/if}
  {#if whole.is && changes.length}<h2>Who saved or changed it</h2><div class="rows">{#each changes as call (call.n)}<CallRow {call} what={false} />{/each}</div>{/if}
  {#if calls.is && whole.is?.history.length}
    <h2>History</h2>
    {#each whole.is.history as event, n (n)}
      {#if event.old_text}<details><summary class="small">{when(Date.parse(event.at))}, <Rich text={event.what} /></summary><p class="said"><Rich text={event.old_text} /></p></details>
      {:else}<p class="small event">{when(Date.parse(event.at))}, <Rich text={event.what} /></p>{/if}
    {/each}
  {/if}
{/if}

<style>
  .gone,
  .newer {
    margin-bottom: 14px;
  }
  .says {
    margin-bottom: 12px;
    font-size: 16px;
    line-height: 1.55;
    max-width: 68ch;
  }
  details,
  .event {
    padding: 4px 0;
    color: var(--ink-2);
  }
  .said {
    margin-top: 6px;
  }
</style>
