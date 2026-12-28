<script lang="ts">
  import { settleProject } from '../lib/chosen.svelte.ts'
  import { data, finished, stage, type Item } from '../lib/data.svelte.ts'
  import { route, to } from '../lib/route.svelte.ts'
  import { count, many } from '../lib/words.ts'
  import Brief from '../parts/Brief.svelte'
  import Chip from '../parts/Chip.svelte'
  import Pick from '../parts/Pick.svelte'
  import TaskRow from '../parts/TaskRow.svelte'

  settleProject()
  let q = $state(route.ask('q'))
  const as = $derived(route.ask('as') || 'board')
  const words = $derived(route.ask('q').toLowerCase().split(/\s+/).filter(Boolean))
  const items = $derived(data.tasks.filter((item) => item.project === route.ask('project')))
  const fits = (item: Item) =>
    (!route.ask('kind') || item.kind === route.ask('kind')) &&
    (!route.ask('p') || String(item.priority) === route.ask('p')) &&
    words.every((word) => `${item.id} ${item.title}`.toLowerCase().includes(word))
  const urgent = (a: Item, b: Item) => (a.priority ?? 9) - (b.priority ?? 9) || (a.created ?? 0) - (b.created ?? 0)
  const ended = (item: Item) => item.states.at(-1)?.[0] ?? 0
  const columns = $derived.by(() => {
    const work = items.filter((item) => item.kind !== 'epic' && fits(item))
    const of = (key: string) => work.filter((item) => stage(item) === key).sort(urgent)
    return [
      { key: 'claimed', name: 'In work', all: of('claimed') },
      { key: 'open', name: 'Can start', all: of('open') },
      { key: 'waiting', name: 'Waits', all: of('waiting') },
      { key: 'completed', name: 'Finished', all: work.filter(finished).sort((a, b) => ended(b) - ended(a)) },
    ]
  })
  const kinds = $derived([...new Set(items.map((item) => item.kind))])
  const link = (item: Item) => to('tasks', item.id, { project: route.ask('project'), as: route.ask('as'), q: route.ask('q'), kind: route.ask('kind'), p: route.ask('p') })

  // The tree: epics as they stand in each other, with their work below them when they are open.
  let shut = $state(new Set<string>())
  const rows = $derived.by(() => {
    const filtering = words.length > 0 || !!route.ask('kind') || !!route.ask('p')
    const wanted = new Set<string>()
    if (filtering) {
      for (const item of items.filter(fits)) for (let at: Item | undefined = item; at && !wanted.has(at.id); at = at.place ? data.byId.get(at.place) : undefined) wanted.add(at.id)
    }
    const found: { item: Item; depth: number; below: number }[] = []
    const add = (item: Item, depth: number) => {
      if (filtering && !wanted.has(item.id)) return
      const below = (data.held.get(item.id) ?? []).toSorted((a, b) => Number(finished(a)) - Number(finished(b)) || Number(a.kind !== 'epic') - Number(b.kind !== 'epic') || urgent(a, b))
      found.push({ item, depth, below: below.length })
      if (filtering || !shut.has(item.id)) for (const one of below) add(one, depth + 1)
    }
    items.filter((item) => !item.place || !data.byId.has(item.place)).sort(urgent).forEach((item) => add(item, 0))
    return found
  })
  function toggle(id: string) {
    const next = new Set(shut)
    if (!next.delete(id)) next.add(id)
    shut = next
  }
  const leaves = (id: string): [number, number] =>
    (data.held.get(id) ?? []).reduce(([done, all], item) => {
      const [d, a] = item.kind === 'epic' ? leaves(item.id) : [Number(finished(item)), 1]
      return [done + d, all + a]
    }, [0, 0])

  function key(event: KeyboardEvent) {
    if (event.target instanceof HTMLElement && event.target.matches('input, select')) return
    const by = { j: 1, k: -1 }[event.key]
    if (!by) return
    const links = [...document.querySelectorAll<HTMLAnchorElement>('.view .list [data-row]')]
    const at = links.findIndex((link) => link.ariaCurrent)
    links[Math.max(0, Math.min(links.length - 1, at + by))]?.click()
    links[at + by]?.scrollIntoView({ block: 'nearest' })
  }
</script>

<svelte:window onkeydown={key} />

<div class="view" class:two={route.id}>
  <section class="card list">
    <header class="bar">
      <h1>Tasks</h1>
      <Pick />
      <div class="bar" role="group" aria-label="Show as">
        <button class="pill tight" aria-pressed={as === 'board'} onclick={() => route.set({ as: '' })}>Board</button>
        <button class="pill tight" aria-pressed={as === 'tree'} onclick={() => route.set({ as: 'tree' })}>Tree</button>
      </div>
      {#if data.unread}<span class="small quiet">reading the links of {count(data.unread)} more</span>{/if}
      <select class="field small push" aria-label="Kind" value={route.ask('kind')} onchange={(event) => route.set({ kind: event.currentTarget.value })}>
        <option value="">Any kind</option>{#each kinds as kind (kind)}<option>{kind}</option>{/each}
      </select>
      <select class="field small" aria-label="Priority" value={route.ask('p')} onchange={(event) => route.set({ p: event.currentTarget.value })}>
        <option value="">Any priority</option>{#each [0, 1, 2, 3, 4] as p (p)}<option value={String(p)}>P{p}</option>{/each}
      </select>
      <input class="field" placeholder="Words in the title" aria-label="Words in the title" bind:value={q} oninput={() => route.set({ q })} />
    </header>
    {#if data.tasksAway}
      <p class="empty">{data.tasksAway}</p>
    {:else if as === 'tree'}
      <div class="scroll tree">
        {#each rows as { item, depth, below } (item.id)}
          <div class="branch" style:--d={depth}>
            {#if below}<button aria-label={shut.has(item.id) ? 'Open' : 'Shut'} aria-expanded={!shut.has(item.id)} onclick={() => toggle(item.id)}></button>{:else}<i></i>{/if}
            <div class="grow"><TaskRow {item} href={link(item)} on={item.id === route.id} chip /></div>
            {#if below}
              {@const [done, all] = leaves(item.id)}
              <span class="share" title="{done} of {many(all, 'item')} finished"><b style:width="{all ? (done / all) * 100 : 0}%"></b></span>
            {:else}<span class="share none"></span>{/if}
          </div>
        {/each}
      </div>
    {:else}
      <div class="board">
        {#each columns as column (column.key)}
          <div class="column">
            <h2><Chip state={column.key} />{column.name === 'Finished' ? column.name : ''}<span class="number">{count(column.all.length)}</span></h2>
            <div class="scroll">
              {#each column.all as item (item.id)}<TaskRow {item} href={link(item)} on={item.id === route.id} />{:else}<p class="quiet small none">Nothing {words.length ? 'fits' : 'here'}</p>{/each}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </section>
  {#if route.id}<Brief id={route.id} />{/if}
</div>

<style>
  .two {
    grid-template-columns: minmax(0, 1fr) minmax(400px, 36vw);
  }
  .list {
    display: flex;
    flex-direction: column;
    min-height: 0;
    min-width: 0;
    padding: 16px 16px 8px;
  }
  header select.small {
    height: 28px;
  }
  .board {
    display: grid;
    grid-template-columns: repeat(4, minmax(230px, 1fr));
    gap: 10px;
    flex: 1;
    min-height: 0;
    overflow-x: auto;
  }
  .column {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: 12px 6px 6px;
    border: 1px solid var(--line);
    border-radius: 16px;
    background: color-mix(in srgb, var(--well) 60%, transparent);
  }
  .column h2 {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 8px 10px;
  }
  .column .number {
    margin-left: auto;
    font-size: 25px;
  }
  .two .column :global(.id) {
    display: none;
  }
  .none {
    padding: 4px 10px;
  }
  .tree {
    flex: 1;
  }
  .branch {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-left: calc(var(--d) * 20px);
    content-visibility: auto;
    contain-intrinsic-height: 32px;
  }
  .branch > button,
  .branch > i {
    flex: 0 0 18px;
    height: 18px;
  }
  .branch > button::before {
    content: '';
    display: block;
    width: 6px;
    height: 6px;
    margin: auto;
    border: solid var(--ink-3);
    border-width: 0 1.5px 1.5px 0;
    transform: rotate(45deg);
  }
  .branch > button[aria-expanded='false']::before {
    transform: rotate(-45deg);
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .share {
    flex: 0 0 70px;
    height: 5px;
    border-radius: 9px;
    background: var(--raised);
    overflow: hidden;
  }
  .share.none {
    background: none;
  }
  .share b {
    display: block;
    height: 100%;
    background: var(--verdigris);
  }
</style>
