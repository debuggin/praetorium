<script lang="ts">
  import { filtered as pinList } from '../lib/boards.svelte.ts'
  import { data, get, type Memory } from '../lib/data.svelte.ts'
  import { travel } from '../lib/move.ts'
  import { write } from '../lib/reference.ts'
  import { into, keep, kept, route } from '../lib/route.svelte.ts'
  import { count, many } from '../lib/words.ts'
  import { places } from '../lib/chosen.svelte.ts'
  import Again from '../parts/Again.svelte'
  import Choice from '../parts/Choice.svelte'
  import Copy from '../parts/Copy.svelte'
  import Hold from '../parts/Hold.svelte'
  import { steady } from '../lib/steady.svelte.ts'
  import Fresh from '../parts/Fresh.svelte'
  import Mass from '../parts/Mass.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Side, { type Group } from '../parts/Side.svelte'

  const exact = $derived(route.ask('exact') === 'yes')
  const place = $derived(route.ask('place'))
  const query = $derived(route.ask('q').trim())
  let found = $state.raw<Memory[] | null>(null)
  let wrong = $state('')
  const most = kept('most', 200)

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
  const ghost = $derived(exact ? 'Search memories by exact text' : 'Search memories by meaning')
  const rows = steady(() => shown, (memory) => memory.id, () => [found, place])
  const groups = $derived.by((): Group[] => {
    const ways = [{ key: 'meaning', name: 'By meaning', on: !exact, pick: () => route.set({ exact: '' }) }, { key: 'words', name: 'By exact words', on: exact, pick: () => route.set({ exact: 'yes' }) }]
    return [{ name: 'Search', parts: ways }]
  })
</script>

<div class="view">
  <Side name="Memories" {groups} />
  <section class="card bench">
    <header class="bar">
      <Choice of={places()} name="place" every="All memories" />
      <span>{data.has.memories ? (found ? `${count(shown.length)} found` : many(shown.length, 'memory', 'memories')) : ''}</span>
      <Again />
      <Copy pin={pinList('memories')} all={() => shown.map(write.memory)} n={shown.length} says="memories{query ? ` found for ${JSON.stringify(query)}` : ''}" />
      <input class="field push" placeholder={ghost} aria-label={ghost} value={route.ask('q')} oninput={(event) => route.set({ q: event.currentTarget.value }, false)} />
    </header>
    {#if !data.memoriesAway}<Mass groups={mass} what="memory" />{/if}
    <div class="scroll rows" {@attach keep('list')} {@attach rows.hold}>
      <Fresh n={rows.fresh} take={rows.take} />
      {#if data.memoriesAway || wrong}<Nothing kind="failed" says={data.memoriesAway ?? wrong} />
      {:else}
        <div class="all">
        {#each rows.all.slice(0, most.is) as memory (memory.id)}
          <Hold thing="memory:{memory.id}" line={() => write.memory(memory)}><a class="row memory" {...into(`memory:${memory.id}`)}>
            <p class="lines">{memory.text}</p>
            <span class="small facts">
              <span class="id">{memory.id}</span><span class="place">{memory.place}</span>
              {#if data.resting.get(memory.id)}<span class="quiet">{many(data.resting.get(memory.id)!.length, 'item rests on it', 'items rest on it')}</span>{/if}
              {#if data.links[memory.id]}<span class="quiet">{many(data.links[memory.id].length, 'link')}</span>{/if}
              {#if memory.near !== null}<span class="quiet" data-tip="How near it is to what was asked, of 1">{memory.near.toFixed(2)}</span>{/if}
            </span>
          </a></Hold>
        {:else}
          <Nothing kind={data.has.memories ? 'empty' : 'loading'} says={!data.has.memories ? 'Asking tabula' : exact ? 'No memory has these words. A search by meaning also finds other words for the same.' : 'No memory was found. Try other words, or search everywhere.'} />
        {/each}
        </div>
        {#if shown.length > most.is}<button class="pill more" onclick={() => (most.is += 300)}>Show 300 more</button>{/if}
      {/if}
    </div>
  </section>
</div>

<style>
  input {
    flex: 0 1 380px;
  }
  .memory {
    /* The text to read, and beside it in columns of their own what one compares. */
    display: grid;
    grid-template-columns: minmax(0, 130ch) 200px;
    justify-content: space-between;
    gap: 4px 32px;
    padding: 8px 16px;
    border-radius: var(--radius-in);
    content-visibility: auto;
    contain-intrinsic-height: auto 78px;
  }
  p {
    --n: 3;
  }
  .facts {
    display: grid;
    grid-template-columns: 60px minmax(0, 1fr);
    align-content: start;
    gap: 0 12px;
    line-height: 19px;
  }
  .place {
    overflow-wrap: anywhere;
  }
  .facts > :nth-child(n + 3) {
    grid-column: 1 / -1;
  }
  /* On a very wide screen two stand beside each other, so that the eye need not cross it. */
  @container list (min-width: 1900px) {
    .all {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 0 24px;
    }
  }
  @container list (max-width: 900px) {
    .memory {
      grid-template-columns: minmax(0, 1fr);
    }
    .facts {
      display: flex;
      flex-wrap: wrap;
    }
  }
  .more {
    margin: 12px 12px;
  }
</style>
