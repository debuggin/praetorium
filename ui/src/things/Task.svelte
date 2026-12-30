<script lang="ts">
  import { data, holderOf, inherited, stage, type Claim, type Item } from '../lib/data.svelte.ts'
  import { inWords } from '../lib/heat.ts'
  import { into, to } from '../lib/route.svelte.ts'
  import { thing } from '../lib/things.svelte.ts'
  import { capital, many, priorities, when } from '../lib/words.ts'
  import AgentLink from '../parts/AgentLink.svelte'
  import { write } from '../lib/reference.ts'
  import { lasting } from '../lib/words.ts'
  import Copy from '../parts/Copy.svelte'
  import Entries, { type Entry } from '../parts/Entries.svelte'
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
    memories: string[]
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
  // A copied "holds:" list in the text can precede the current one. Count, copy and show each child once.
  const holds = $derived([...new Map(task?.holds.map((item) => [item.id, item])).values()])
  const holder = $derived(known && holderOf(known))
  const names: Record<string, string> = { failing_before: 'Failing before', passing_after: 'Passing after', purpose: 'What it is for', acceptance: 'Done when' }
  const nice = (name: string) => names[name] ?? name[0].toUpperCase() + name.slice(1).replaceAll('_', ' ')
  const project = $derived(known?.project ?? task?.places.at(-1)?.id ?? '')
  const row = (item: Item) => data.byId.get(item.id) ?? { ...item, project, place: null, needs: [], memories: [], created: null, states: [] }
  const says = (title: string, n: number) => `${n === 1 ? 'item' : 'items'}: ${title === 'Blocked by' ? `what blocks ${id}` : title === 'Blocks' ? `what ${id} blocks` : `what ${id} holds`}`
  /** What holds for it through its epics and its project, by where it comes from. */
  const above = $derived(known ? [...Map.groupBy(inherited(known), ({ via }) => via)] : [])
  const claim = $derived(data.claims.find((claim: Claim) => claim.id === id))
  const ways = $derived([
    { name: 'In the graph', href: to('graph', { project }, [`task:${id}`]) },
    { name: 'Its objects', href: to('objects', { from: `task:${id}` }) },
    ...(calls.is?.total ? [{ name: many(calls.is.total, 'call'), href: to('history', { q: id }) }] : []),
  ])
</script>

{#snippet items(title: string, all: Item[])}
  {#if all.length}
    <h2 class="copies">{title}<Copy all={() => all.map((item) => write.task(row(item)))} n={all.length} says={says(title, all.length)} /></h2>
    <div class="rows">{#each all as item (item.id)}<TaskRow item={row(item)} />{/each}</div>
  {/if}
{/snippet}

{#if whole.wrong && !known}
  <Nothing kind="failed" says={whole.wrong} />
{:else}
  <!-- The list knows the title already, so that much stands at once. -->
  <Head line={() => write.task({ id, project, title: known?.title ?? task?.item.title ?? '' })} {id} state={known ? stage(known) : task?.item.state} title={known?.title ?? task?.item.title ?? ''} {ways}>
    {#snippet facts()}{#if known}{capital(known.kind)}{#if known.priority !== null}, priority {known.priority}: {priorities[known.priority]?.toLowerCase()}{/if}{/if}{/snippet}
  </Head>
  {#if holder}
    <h2>Assigned to</h2>
    <div class="rows"><AgentLink id={holder} note="Since {when(Date.parse(known!.holder!.split(' since ')[1]?.replace(' ', 'T')))}" /></div>
    {#if claim}<p class="small quiet">{claim.seen ? `That agent gave its last sign ${lasting(Date.now() - claim.seen)} ago. ` : ''}{claim.named ? `A call named this item ${lasting(Date.now() - claim.named)} ago.` : 'No call has named it.'}</p>{/if}
  {/if}
  {#if task}
    {@render items('Blocked by', task.needs)}
    {@render items('Blocks', task.makes_possible)}
    {#each task.texts as text, n (n)}<h2>{nice(text.name)}</h2><p class="text"><Rich text={text.text} /></p>{/each}
    {#if task.memories.length}
      <h2>Rests on</h2>
      <div class="rows">{#each task.memories as id (id)}<MemoryLink {id} />{/each}</div>
    {/if}
    {#if above.length}
      <h2>Holds here too, from what it stands in</h2>
      {#each above as [via, all] (via)}
        <details>
          <summary>{all.length} from {data.byId.get(via)?.title ?? via}</summary>
          <div class="rows">{#each all as { id } (id)}<MemoryLink {id} />{/each}</div>
        </details>
      {/each}
    {/if}
    {@render items(`Holds ${many(holds.length, 'item')}`, holds)}
    <h2>Stands in</h2>
    <div class="rows">
      {#each task.places as place (place.id)}
        <a class="row who" {...into(data.byId.has(place.id) ? `task:${place.id}` : `project:${place.id}`)}><span class="lines">{place.title}</span></a>
      {/each}
    </div>
    <Entries title="Comments" all={task.comments} open />
    {#if task.notes.length}<h2>Notes</h2>{#each task.notes as note (note)}<p class="text small quiet"><Rich text={note} /></p>{/each}{/if}
    <Entries title="History" all={task.history.map((entry) => ({ ...entry, text: inWords(entry.text) }))} />
  {:else}
    <Nothing kind={whole.wrong ? 'failed' : 'loading'} says={whole.wrong || 'Asking pensum'} />
  {/if}
{/if}
