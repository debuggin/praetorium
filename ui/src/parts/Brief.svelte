<script lang="ts">
  // One task whole, as pensum tells it now.
  import { data, get, holderOf, stage, type Item } from '../lib/data.svelte.ts'
  import { route, to } from '../lib/route.svelte.ts'
  import { priorities } from '../lib/words.ts'
  import Chip from './Chip.svelte'
  import Icon from './Icon.svelte'
  import Rich from './Rich.svelte'

  type Entry = { at: string; who: string; text: string }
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
  let brief = $state.raw<Whole | null>(null)
  let wrong = $state('')
  $effect(() => {
    void data.tasks
    const stop = new AbortController()
    get<Whole>(`task/${encodeURIComponent(id)}`, {}, stop.signal).then(
      (found) => ((brief = found), (wrong = '')),
      (e) => stop.signal.aborted || ((wrong = e.message), (brief = null)),
    )
    return () => stop.abort()
  })
  const known = $derived(data.byId.get(id))
  const holder = $derived(known && holderOf(known))
  const names: Record<string, string> = {
    failing_before: 'Failing before', passing_after: 'Passing after', purpose: 'What it is for', acceptance: 'Done when',
  }
  const nice = (name: string) => names[name] ?? name[0].toUpperCase() + name.slice(1).replaceAll('_', ' ')
  const link = (item: { id: string }) => to('tasks', item.id, { project: data.byId.get(item.id)?.project ?? '', as: route.ask('as') })
</script>

{#snippet items(title: string, all: Item[])}
  {#if all.length}
    <section>
      <h3>{title}</h3>
      {#each all as item (item.id)}
        <a class="item" href={link(item)}><span class="id">{item.id}</span><span class="cut">{item.title}</span><Chip state={stage(data.byId.get(item.id) ?? item)} /></a>
      {/each}
    </section>
  {/if}
{/snippet}

{#snippet entries(title: string, all: Entry[], open: boolean)}
  {#if all.length}
    <details {open}>
      <summary><h3>{title} ({all.length})</h3></summary>
      {#each all as entry, n (n)}
        <div class="entry">
          <p class="quiet small">{entry.at.replace('Z', ' UTC')}, <a href={to('agents', entry.who.split('/').slice(2).join('/'))}>{entry.who.split('/').slice(0, 2).join(' ')}</a></p>
          <p><Rich text={entry.text} /></p>
        </div>
      {/each}
    </details>
  {/if}
{/snippet}

<article class="card scroll">
  {#if wrong}
    <p class="empty">{wrong}</p>
  {:else if brief}
    <header>
      <span class="id">{brief.item.id}</span>
      <Chip state={known ? stage(known) : brief.item.state} />
      {#if brief.item.priority !== null}<span class="small quiet" title={priorities[brief.item.priority]}>P{brief.item.priority}</span>{/if}
      <a class="pill tight push" href={to('graph', id, { project: known?.project ?? '' })}><Icon name="graph" size={14} />In the graph</a>
      <a class="pill tight" href={to('objects', `task:${id}`)}><Icon name="objects" size={14} />As object</a>
    </header>
    <h1>{brief.item.title}</h1>
    <p class="places small quiet">
      {brief.item.kind} in {#each brief.places as place, n (n)}{#if n},&nbsp;{/if}<a href={data.byId.has(place.id) ? link(place) : to('tasks', '', { project: place.id })}>{place.title}</a>{/each}
    </p>
    {#each brief.notes as note (note)}<p class="small note"><Rich text={note} /></p>{/each}
    {#if holder}<p class="small"><a class="who" href={to('agents', holder)}>Show the agent that has it</a></p>{/if}
    {@render items('Waits for', brief.needs)}
    {@render items('Makes possible', brief.makes_possible)}
    {#each brief.texts as text (text.name)}
      <section><h3>{nice(text.name)}</h3><p><Rich text={text.text} /></p></section>
    {/each}
    {#if brief.memories.length}
      <section>
        <h3>Rests on these memories</h3>
        {#each brief.memories as memory, n (n)}
          <a class="item" href={to('memories', memory.id)}>
            <span class="id">{memory.id}</span><span class="cut">{data.memoryById.get(memory.id)?.text ?? 'kept elsewhere'}</span>
            {#if memory.from}<span class="small quiet from">from {memory.from}</span>{/if}
          </a>
        {/each}
      </section>
    {/if}
    {@render items('Holds', brief.holds)}
    {@render entries('Comments', brief.comments, true)}
    {@render entries('History', brief.history, false)}
  {:else}
    <p class="empty quiet">Asking pensum for {id}</p>
  {/if}
</article>

<style>
  article {
    padding: 18px 20px 26px;
  }
  h1 {
    font-size: 21px;
    font-weight: 400;
    text-wrap: pretty;
    max-width: 46ch;
  }
  h3 {
    font-size: 13px;
    color: var(--ink-3);
    margin-bottom: 5px;
  }
  .places {
    margin: 8px 0 4px;
  }
  .places a:hover,
  .who {
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
    text-underline-offset: 3px;
  }
  .note {
    color: var(--ink-2);
  }
  section,
  details {
    margin-top: 18px;
  }
  section > p,
  .entry > p {
    max-width: 78ch;
  }
  summary h3 {
    display: inline;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 31px;
    padding: 0 10px;
    margin: 0 -10px;
    border-radius: 9px;
  }
  .item:hover {
    background: var(--raised);
  }
  .item .cut {
    flex: 1;
  }
  .from {
    white-space: nowrap;
  }
  .entry {
    margin-top: 10px;
    padding-left: 12px;
    border-left: 2px solid var(--line);
  }
</style>
