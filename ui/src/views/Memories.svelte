<script lang="ts">
  import { data, get, type Memory } from '../lib/data.svelte.ts'
  import { travel } from '../lib/move.ts'
  import { write } from '../lib/reference.ts'
  import { into, keep, route } from '../lib/route.svelte.ts'
  import { count, many } from '../lib/words.ts'
  import Copy from '../parts/Copy.svelte'
  import Hold from '../parts/Hold.svelte'
  import { steady } from '../lib/steady.svelte.ts'
  import Fresh from '../parts/Fresh.svelte'
  import Mass from '../parts/Mass.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Side, { type Group } from '../parts/Side.svelte'

  let q = $state(route.ask('q'))
  const exact = $derived(route.ask('exact') === 'yes')
  const place = $derived(route.ask('place'))
  const query = $derived(route.ask('q').trim())
  let found = $state.raw<Memory[] | null>(null)
  let wrong = $state('')
  let most = $state((route.sight('most') as number) ?? 200)

  $effect(() => {
    void (exact || data.memories)
    const words = { q: query, exact, project: place === 'global' ? '' : place }
    if (!words.q) return void ((found = null), (wrong = ''))
    const stop = new AbortController()
    const timer = setTimeout(
      () => get<Memory[]>('memories/find', words, stop.signal).then((all) => travel(() => ((found = all), (wrong = ''))), (e) => stop.signal.aborted || ((found = []), (wrong = e.message))),
      180,
    )
    return () => (clearTimeout(timer), stop.abort())
  })
  // Tabula gives the global ones beside those of a project; here a place means just that place.
  const shown = $derived((found ?? data.memories).filter((memory) => !place || memory.place === place))
  /** All memories by the place where they hold; the more items rest on one, the stronger it stands out. */
  const mass = $derived.by(() => {
    const hits = found && new Set(shown.map((memory) => memory.id))
    const rests = (id: string) => data.resting.get(id)?.length ?? 0
    return [...Map.groupBy(data.memories, (memory) => memory.place)].sort((a, b) => b[1].length - a[1].length).map(([name, all]) => ({
      name: `${count(all.length)} ${name}`,
      cells: all.toSorted((a, b) => rests(b.id) - rests(a.id)).map((memory) => ({
        thing: `memory:${memory.id}`, title: `${memory.id}, ${many(rests(memory.id), 'item rests', 'items rest')} on it: ${memory.text.split('\n')[0].slice(0, 160)}`,
        colour: hits?.has(memory.id) ? 'ember' : 'steel', strong: hits ? (hits.has(memory.id) ? 1 : 0.1) : place && place !== memory.place ? 0 : Math.min(1, 0.12 + rests(memory.id) / 24),
      })),
    }))
  })
  const rows = steady(() => shown, (memory) => memory.id, () => [found, place])
  const groups = $derived.by((): Group[] => {
    const places = [...Map.groupBy(data.memories, (memory) => memory.place)].sort((a, b) => b[1].length - a[1].length)
    const every = { key: '', name: 'Everywhere', count: data.memories.length, on: !place, pick: () => route.set({ place: '' }) }
    const ways = [{ key: 'meaning', name: 'By meaning', on: !exact, pick: () => route.set({ exact: '' }) }, { key: 'words', name: 'By exact words', on: exact, pick: () => route.set({ exact: 'yes' }) }]
    return [{ name: 'Search', parts: ways }, { name: 'Where they hold', parts: [every, ...places.map(([name, all]) => ({ key: name, name, count: all.length, on: place === name, pick: () => route.set({ place: name }) }))] }]
  })
</script>

<div class="view">
  <Side name="Memories" {groups} />
  <section class="card bench">
    <header class="bar">
      <span>{data.has.memories ? (found ? `${count(shown.length)} found` : many(shown.length, 'memory', 'memories')) : ''}</span>
      <Copy all={() => shown.map(write.memory)} n={shown.length} says="memories{query ? ` found for ${JSON.stringify(query)}` : ''}" />
      <input class="field push" placeholder={exact ? 'These very words' : 'What it is about'} aria-label="Search memories" bind:value={q} oninput={() => route.set({ q })} />
    </header>
    {#if data.memories.length}<Mass groups={mass} what="memory" />{/if}
    <div class="scroll rows" {@attach keep('list')} {@attach rows.hold}>
      <Fresh n={rows.fresh} take={rows.take} />
      {#if data.memoriesAway || wrong}<Nothing kind="failed" says={data.memoriesAway ?? wrong} />
      {:else}
        {#each rows.all.slice(0, most) as memory (memory.id)}
          <Hold thing="memory:{memory.id}" line={() => write.memory(memory)}><a class="row memory" {...into(`memory:${memory.id}`)}>
            {#if memory.near !== null}<span class="near small quiet" title="How near it is to what was asked, of 1">{memory.near.toFixed(2)}</span>{/if}
            <p>{memory.text.length > 420 ? `${memory.text.slice(0, 420)}…` : memory.text}</p>
            <span class="small quiet"><span class="id">{memory.id}</span> {memory.place}{#if data.links[memory.id]}, {many(data.links[memory.id].length, 'link')}{/if}{#if data.resting.get(memory.id)}, {many(data.resting.get(memory.id)!.length, 'item rests', 'items rest')} on it{/if}</span>
          </a></Hold>
        {:else}
          <Nothing kind={data.has.memories ? 'empty' : 'loading'} says={!data.has.memories ? 'Asking tabula' : exact ? 'No memory has these words. A search by meaning also finds other words for the same.' : 'No memory was found. Try other words, or search everywhere.'} />
        {/each}
        {#if shown.length > most}<button class="pill more" onclick={() => ((most += 300), route.sight('most', most))}>Show 300 more</button>{/if}
      {/if}
    </div>
  </section>
</div>

<style>
  input {
    flex: 0 1 380px;
  }
  .memory {
    display: block;
    padding: 9px 14px;
    border-radius: 10px;
    content-visibility: auto;
    contain-intrinsic-height: auto 78px;
  }
  p {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    max-width: 112ch;
  }
  .id {
    margin-right: 8px;
  }
  .near {
    float: right;
    margin-left: 14px;
  }
  .more {
    margin: 10px 12px;
  }
</style>
