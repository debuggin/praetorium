<script lang="ts">
  import { data, holderOf, stage, type Item } from '../lib/data.svelte.ts'
  import { into, to } from '../lib/route.svelte.ts'
  import { thing } from '../lib/things.svelte.ts'
  import { many, priorities } from '../lib/words.ts'
  import Entries, { type Entry } from '../parts/Entries.svelte'
  import Glyph from '../parts/Glyph.svelte'
  import Head from '../parts/Head.svelte'
  import MemoryLink from '../parts/MemoryLink.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Rich from '../parts/Rich.svelte'
  import TaskRow from '../parts/TaskRow.svelte'

  type Whole = {
    item: Item
    notes: string[]
    places: { id: string; title: string }[]
    needs: Item[]
    makes_possible: Item[]
    memories: { id: string; from: string | null }[]
    texts: { name: string; text: string }[]
    holds: Item[]
    comments: Entry[]
    history: Entry[]
  }
  let { id }: { id: string } = $props()
  const known = $derived(data.byId.get(id))
  const whole = thing<Whole>(() => `task/${encodeURIComponent(id)}`, () => ({}), () => known)
  const calls = thing<{ total: number }>(() => 'calls', () => ({ q: id }), () => data.calls)
  const task = $derived(whole.is)
  const holder = $derived(known && holderOf(known))
  const names: Record<string, string> = { failing_before: 'Failing before', passing_after: 'Passing after', purpose: 'What it is for', acceptance: 'Done when' }
  const nice = (name: string) => names[name] ?? name[0].toUpperCase() + name.slice(1).replaceAll('_', ' ')
  const project = $derived(known?.project ?? task?.places.at(-1)?.id ?? '')
  const row = (item: Item) => data.byId.get(item.id) ?? { ...item, project, place: null, needs: [], memories: [], created: null, states: [] }
  const ways = $derived([
    { name: 'In the graph', href: to('graph', { project }, [`task:${id}`]) },
    { name: 'Its objects', href: to('objects', { from: `task:${id}` }) },
    ...(calls.is?.total ? [{ name: many(calls.is.total, 'call'), href: to('history', { q: id }) }] : []),
  ])
</script>

{#snippet items(title: string, all: Item[])}
  {#if all.length}
    <h2>{title}</h2>
    <div class="rows">{#each all as item (item.id)}<TaskRow item={row(item)} />{/each}</div>
  {/if}
{/snippet}

{#if whole.wrong && !known}
  <Nothing kind="failed" says={whole.wrong} />
{:else}
  <!-- The list knows the title already, so that much stands at once. -->
  <Head {id} state={known ? stage(known) : task?.item.state} title={known?.title ?? task?.item.title ?? ''} {ways}>
    {#snippet facts()}{#if known}{known.kind}{#if known.priority !== null}, priority {known.priority}: {priorities[known.priority]?.toLowerCase()}{/if}{/if}{/snippet}
  </Head>
  {#if holder}
    <h2>Has it now</h2>
    <div class="rows"><a class="row who" {...into(`agent:${holder}`)}><Glyph state={data.liveById.get(holder)?.state ?? 'ended'} /><span class="cut">{data.names.get(holder) ?? holder}</span><span class="small quiet push">since {known!.holder!.split(' since ')[1]?.replace('Z', ' UTC')}</span></a></div>
  {/if}
  {#if task}
    {@render items('Waits for', task.needs)}
    {@render items('Makes possible', task.makes_possible)}
    {#each task.texts as text (text.name)}<h2>{nice(text.name)}</h2><p class="text"><Rich text={text.text} /></p>{/each}
    {#if task.memories.length}
      <h2>Rests on</h2>
      <div class="rows">{#each task.memories as memory, n (n)}<MemoryLink id={memory.id} from={memory.from} />{/each}</div>
    {/if}
    {@render items(`Holds ${many(task.holds.length, 'item')}`, task.holds)}
    <h2>Stands in</h2>
    <div class="rows">
      {#each task.places as place (place.id)}
        <a class="row who" {...into(data.byId.has(place.id) ? `task:${place.id}` : `project:${place.id}`)}><span class="cut">{place.title}</span></a>
      {/each}
    </div>
    <Entries title="Comments" all={task.comments} open />
    {#if task.notes.length}<h2>Notes</h2>{#each task.notes as note (note)}<p class="text small quiet"><Rich text={note} /></p>{/each}{/if}
    <Entries title="History" all={task.history} />
  {:else}
    <Nothing kind={whole.wrong ? 'failed' : 'loading'} says={whole.wrong || 'Asking pensum'} />
  {/if}
{/if}
