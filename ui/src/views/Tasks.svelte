<script lang="ts">
  import { filtered as pinList } from '../lib/boards.svelte.ts'
  import { columnOf, hiding, tasksMatching } from '../lib/filters.ts'
  import { reach } from '../lib/chain.ts'
  import { clock } from '../lib/clock.svelte.ts'
  import { inChosen, projects, settleProject } from '../lib/chosen.svelte.ts'
  import { data, finished, stage, type Item } from '../lib/data.svelte.ts'
  import { travel } from '../lib/move.ts'
  import { todays } from '../lib/progress.ts'
  import { write } from '../lib/reference.ts'
  import { keep, kept, route } from '../lib/route.svelte.ts'
  import { capital, count, many, priorities } from '../lib/words.ts'
  import Again from '../parts/Again.svelte'
  import Choice from '../parts/Choice.svelte'
  import Copy from '../parts/Copy.svelte'
  import { steady } from '../lib/steady.svelte.ts'
  import Fresh from '../parts/Fresh.svelte'
  import Glyph from '../parts/Glyph.svelte'
  import { look, word } from '../lib/heat.ts'
  import Mass from '../parts/Mass.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Num from '../parts/Num.svelte'
  import Side, { type Group, type Part } from '../parts/Side.svelte'
  import States from '../parts/States.svelte'
  import TaskRow from '../parts/TaskRow.svelte'

  settleProject()
  const as = $derived(route.ask('as') || 'board')
  const words = $derived(route.ask('q').toLowerCase().split(/\s+/).filter(Boolean))
  const items = $derived(data.tasks.filter(inChosen))
  const STATES = ['claimed', 'open', 'waiting', 'finished', 'closed']
  const hidden = $derived(hiding(route.hides()))
  $effect(() => {
    if (route.hides().has('completed')) route.settle({ hide: [...hidden].join(',') })
  })
  const today = $derived(route.ask('today'))
  const fits = $derived(tasksMatching(Object.fromEntries(route.now.words), hidden))
  const filtering = $derived(words.length > 0 || !!route.ask('kind') || !!route.ask('p') || !!today || hidden.size > 0)
  const fitting = $derived(items.filter(fits))
  const urgent = (a: Item, b: Item) => (a.priority ?? 9) - (b.priority ?? 9) || (a.created ?? 0) - (b.created ?? 0)
  const ended = (item: Item) => item.states.at(-1)?.[0] ?? 0
  const columns = $derived.by(() => {
    const work = items.filter((item) => item.kind !== 'epic' && fits(item))
    const of = (key: string) => work.filter((item) => stage(item) === key).sort(urgent)
    const all = [
      { key: 'claimed', all: of('claimed') },
      { key: 'open', all: of('open') },
      { key: 'waiting', all: of('waiting') },
      ...['finished', 'closed'].map((key) => ({ key, all: work.filter((item) => columnOf(item) === key).sort((a, b) => ended(b) - ended(a)) })),
    ]
    return all.filter(({ key }) => !hidden.has(key))
  })
  const states = $derived.by(() => {
    const all = Map.groupBy(items.filter((item) => item.kind !== 'epic'), columnOf)
    return STATES.map((state) => ({ state, n: all.get(state)?.length ?? 0 }))
  })
  /** What was finished or opened today is one list, whatever state it has come to. */
  const those = $derived(today ? todays(data.tasks, today, clock.now).filter((item) => inChosen(item) && fits(item)) : [])
  const day = steady(() => those, (item) => item.id, () => asked)
  /** Every item under the epic it stands in, one step below the top; what is assigned first, what is finished last. */
  const mass = $derived.by(() => {
    const work = items.filter((item) => item.kind !== 'epic')
    const top = (item: Item) => {
      const way = [item]
      for (let up = item.place ? data.byId.get(item.place) : undefined; up && !way.includes(up); up = up.place ? data.byId.get(up.place) : undefined) way.push(up)
      return way.length > 2 ? way.at(-2)! : way.at(-1)!
    }
    const order = ['claimed', 'open', 'waiting', 'fresh', 'completed', 'closed']
    const groups = [...Map.groupBy(work, (item) => { const place = top(item); return place === item ? 'in no epic' : place.title })].sort((a, b) => b[1].length - a[1].length)
    return groups.map(([name, all]) => ({
      name: `${count(all.length)} ${name}`,
      cells: all.map((item) => ({ item, at: order.indexOf(stage(item)) })).sort((a, b) => a.at - b.at || urgent(a.item, b.item)).map(({ item }) => ({
        thing: `task:${item.id}`, title: `${item.id}, ${look(stage(item)).word}: ${item.title}`, colour: stage(item) === 'open' ? 'ink-3' : look(stage(item)).colour,
        strong: filtering && !fits(item) ? 0 : stage(item) === 'claimed' ? 1 : stage(item) === 'open' ? 0.35 + 0.13 * (4 - (item.priority ?? 4)) : 0.55,
      })),
    }))
  })
  const asked = $derived([route.ask('project'), route.ask('q'), route.ask('kind'), route.ask('p'), today, route.ask('hide')].join(' '))
  const lists = Object.fromEntries(STATES.map((key) => [key, steady(() => columns.find((column) => column.key === key)?.all ?? [], (item) => item.id, () => asked)]))
  const groups = $derived.by((): Group[] => {
    const shapes = [{ key: 'board', name: 'Board', on: as === 'board', pick: () => route.set({ as: '' }) }, { key: 'tree', name: 'Tree of epics', on: as === 'tree', pick: () => route.set({ as: 'tree' }) }]
    // Two choices that leave each other alone. Each has an entry for none, so that one is always marked, and each entry
    // tells how many there are with it and with what the other choice is.
    const kind = route.ask('kind')
    const whole: [string, Item[]][] = [['', items], ...['finished', 'opened'].map((what): [string, Item[]] => [what, todays(data.tasks, what, clock.now).filter(inChosen)])]
    const all = whole.find(([what]) => what === today)?.[1] ?? []
    const counted = (items: Item[], kind: string) => (kind ? items.filter((item) => item.kind === kind).length : items.length)
    const kinds: Part[] = ['', ...new Set(items.map((item) => item.kind))].map((one) => ({ key: one, name: one ? capital(one) : 'All kinds', count: counted(all, one), on: kind === one, pick: () => route.set({ kind: one }) }))
    const days: Part[] = whole.map(([what, items]) => ({ key: what, name: what ? capital(what) : 'Off', count: counted(items, kind), on: today === what, pick: () => route.set({ today: what }) }))
    return [{ parts: shapes }, { name: 'Kinds', parts: kinds }, { name: 'Today', parts: days }]
  })

  // The tree: epics as they stand in each other, with their work below them when they are open.
  const folded = kept<string[]>('shut', [])
  const shut = $derived(new Set(folded.is))
  const rows = $derived.by(() => {
    const wanted = new Set<string>()
    if (filtering) for (const item of items.filter(fits)) for (let at: Item | undefined = item; at && !wanted.has(at.id); at = at.place ? data.byId.get(at.place) : undefined) wanted.add(at.id)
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
  const whole = (item: Item) => [...reach(item.id, (id) => (data.held.get(id) ?? []).map((one) => one.id))].map((id) => data.byId.get(id)!)
  const branches = steady(() => rows, ({ item }) => item.id, () => [asked, shut])
  function toggle(id: string) {
    const next = new Set(shut)
    if (!next.delete(id)) next.add(id)
    travel(() => (folded.is = [...next]))
  }
  const shares = $derived.by(() => {
    const shares = new Map<string, [number, number]>()
    const of = (id: string): [number, number] => {
      const known = shares.get(id)
      if (known) return known
      const sum: [number, number] = [0, 0]
      for (const item of data.held.get(id) ?? []) {
        const [done, all] = item.kind === 'epic' ? of(item.id) : [Number(finished(item)), 1]
        sum[0] += done
        sum[1] += all
      }
      shares.set(id, sum)
      return sum
    }
    for (const item of items) if (item.kind === 'epic') of(item.id)
    return shares
  })
</script>

<div class="view">
  <Side name="Tasks" {groups} />
  <section class="card bench">
    {#if data.has.tasks || data.tasksAway}
      <header class="bar">
        <Choice of={projects()} all="all" />
        <span>{data.has.tasks ? many(filtering ? fitting.length : items.length, 'item') : ''}</span>
        {#if data.unread}<span class="small quiet">Reading the links of {count(data.unread)} more</span>{/if}
        <States of={states} />
        <select class="field push" aria-label="Priority" value={route.ask('p')} onchange={(event) => route.set({ p: event.currentTarget.value })}>
          <option value="">Any priority</option>{#each priorities as says, p (p)}<option value={String(p)}>{p}: {says}</option>{/each}
        </select>
      <Again />
        <Copy pin={pinList('tasks')} all={() => fitting.map(write.task)} n={fitting.length} says="items{filtering ? ' that fit the filter' : ' in all'}" />
        <input class="field" placeholder="Filter tasks by title" aria-label="Filter tasks by title" value={route.ask('q')} oninput={(event) => route.set({ q: event.currentTarget.value }, false)} />
      </header>
      {#if !data.tasksAway}<Mass groups={mass} what="item" />{/if}
    {/if}
    {#if data.tasksAway}
      <Nothing kind="failed" says={data.tasksAway} />
    {:else if !data.has.tasks}
      <Nothing kind="loading" says="Asking pensum" />
    {:else if as === 'tree'}
      <div class="scroll rows" {@attach keep('tree')} {@attach branches.hold}>
        <Fresh n={branches.fresh} take={branches.take} />
        {#each branches.all as { item, depth, below } (item.id)}
          <div class="branch" style:--d={depth}>
            {#if below}<button aria-label={shut.has(item.id) ? 'Open' : 'Shut'} aria-expanded={!shut.has(item.id)} onclick={() => toggle(item.id)}></button>{:else}<i></i>{/if}
            <div class="grow"><TaskRow {item} /></div>
            {#if item.kind === 'epic'}
              <Copy pin={'task:' + item.id} all={() => whole(item).map(write.task)} n={whole(item).length} says="items in {item.id}, with itself" />
              {const [done, all] = $derived(shares.get(item.id) ?? [0, 0])}
              <span class="share small">{count(all - done)} left</span>
            {:else}<span class="share"></span>{/if}
          </div>
        {:else}<Nothing kind="empty" says={filtering ? 'No item fits these filters.' : 'There is no item here yet.'} />{/each}
      </div>
    {:else if today}
      <div class="column day">
        <h2><Glyph state={today === 'finished' ? 'finished' : 'open'} /><span class="cut">{capital(today)} today</span><Copy pin={pinList('tasks')} all={() => those.map(write.task)} n={those.length} says="items, {today} today" /><span class="number"><Num of={those.length} /></span></h2>
        <div class="scroll rows" {@attach keep('today')} {@attach day.hold}>
          <Fresh n={day.fresh} take={day.take} />
          <div class="pairs">{#each day.all as item (item.id)}<TaskRow {item} glyph={today === 'opened'} bare />{:else}<p class="quiet small nil">Nothing fits</p>{/each}</div>
        </div>
      </div>
    {:else}
      <div class="board" style:--columns={columns.length}>
        {#each columns as column (column.key)}
          {const list = $derived(lists[column.key])}
          <div class="column" data-move="column {column.key}">
            <h2><Glyph state={column.key} /><span class="cut">{word(column.key)}</span><Copy pin={pinList('tasks', { hide: states.map((s) => s.state).filter((s) => s !== column.key).join(',') })} all={() => column.all.map(write.task)} n={column.all.length} says="items, {word(column.key).toLowerCase()}{filtering ? ', that fit the filter' : ''}" /><span class="number"><Num of={column.all.length} /></span></h2>
            <div class="scroll rows" {@attach keep(column.key)} {@attach list.hold}>
              <Fresh n={list.fresh} take={list.take} />
              {#each list.all as item (item.id)}<TaskRow {item} glyph={false} bare />{:else}<p class="quiet small nil">{filtering ? 'Nothing fits' : 'Nothing here'}</p>{/each}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </section>
</div>

<style>
  /* In a low window leave the height to the list, as on a phone on its side. */
  @media (max-height: 500px) {
    .bench > :global(.mass) { display: none }
    .bench > header.bar { flex-wrap: nowrap; overflow-x: auto }
    :global(#app) .bench > header.bar > :global(*) { flex: none; max-width: none }
    /* A single column needn't leave space for a glimpse of the next one. */
    :global(#app) .board:has(> .column:only-child) { grid-template-columns: 1fr }
  }
  .board {
    display: grid;
    grid-template-columns: repeat(var(--columns), minmax(200px, 1fr));
    gap: 12px;
    flex: 1;
    min-height: 0;
    padding: 0 6px 12px;
    overflow-x: auto;
  }
  .column {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: 12px 4px 4px;
    border: 1px solid var(--line);
    border-radius: var(--radius-in);
    background: var(--well);
  }
  .day {
    --half: 560px;
    flex: 1;
    margin: 0 6px 12px;
  }
  .column h2 {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
    padding: 0 12px 8px;
  }
  .column .number {
    margin-left: auto;
    font-size: 24px;
    white-space: nowrap;
  }
  /* In a narrow column the name needs the room until one looks there. */
  .board .column:not(:hover, :focus-within) h2 > :global(.copy),
  .board .column:not(:hover, :focus-within) h2 > :global(.pin:not(:focus-visible)) {
    display: none;
  }
  .nil {
    padding: 4px 12px;
  }
  .branch {
    display: flex;
    align-items: center;
    gap: 4px;
    padding-left: calc(var(--d) * 20px);
    content-visibility: auto;
    contain-intrinsic-height: auto 32px;
  }
  .branch:nth-child(-n + 40) {
    content-visibility: visible;
  }
  .branch > button,
  .branch > i {
    flex: 0 0 18px;
    height: 24px;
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
    transition: transform var(--quick) var(--ease);
  }
  .branch > button[aria-expanded='false']::before {
    transform: rotate(-45deg);
  }
  .branch > :global(.copy) {
    width: 58px;
    opacity: 0;
  }
  .branch:hover > :global(.copy),
  .branch > :global(.copy:focus-visible) {
    opacity: 1;
  }
  .grow {
    flex: 1;
    min-width: 0;
  }
  .share {
    flex: 0 0 64px;
    margin-right: 12px;
    color: var(--ink-2);
    text-align: right;
  }
</style>
