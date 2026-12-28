<script lang="ts">
  // The tasks and the memories as graphs.
  import { card } from '../lib/cards.ts'
  import { phone } from '../lib/phone.ts'
  import Near from '../parts/Near.svelte'
  import { epicLinks, longest, reach } from '../lib/chain.ts'
  import { inChosen, places, projects, settleProject } from '../lib/chosen.svelte.ts'
  import { data, finished, stage, type Item } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { route, split, to } from '../lib/route.svelte.ts'
  import { many } from '../lib/words.ts'
  import { visits } from '../lib/store.ts'
  import Again from '../parts/Again.svelte'
  import Choice from '../parts/Choice.svelte'
  import Copy from '../parts/Copy.svelte'
  import Graph, { type Dot, type Line } from '../parts/Graph.svelte'
  import Key from '../parts/Key.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Num from '../parts/Num.svelte'
  import States from '../parts/States.svelte'
  import Side, { type Group } from '../parts/Side.svelte'

  settleProject(() => route.ask('by') !== 'memories')
  let graph = $state<Graph>()
  const by = $derived(route.ask('by') || 'order')
  const ROOT = 'graph-root'
  let rootLast = $state(visits.getItem(ROOT) === 'last')
  function placeRoot(last: boolean) {
    rootLast = last
    visits.setItem(ROOT, last ? 'last' : 'first')
  }
  const kind = $derived(by === 'memories' ? 'memory' : 'task')
  const project = $derived(route.ask('project'))
  /** What is finished is hidden until one asks for it. */
  const USUAL = 'fresh,completed,closed,alone'
  const hidden = $derived(route.hides(USUAL))
  /** The last thing of the way that this graph can show. */
  const picked = $derived(route.way.map(split).findLast(([own]) => own === kind)?.[1] ?? '')
  const only = $derived(route.ask('only') === 'yes' && !!picked)
  const every = $derived(data.tasks.filter(inChosen))
  const shows = (item: Item) => !hidden.has(stage(item))
  const items = $derived(every.filter((item) => shows(item) || item.id === picked))
  const states = $derived.by(() => {
    const all = Map.groupBy(every, stage)
    const states = ['claimed', 'open', 'waiting', 'fresh', 'completed', 'closed'].map((state) => ({ state, n: all.get(state)?.length ?? 0 }))
    return by === 'order' ? [...states, { state: 'alone', n: alone }] : states
  })

  const needs = (id: string) => data.byId.get(id)?.needs ?? []
  const after = (id: string) => (data.after.get(id) ?? []).map((item) => item.id)
  const above = (id: string) => [data.byId.get(id)?.place ?? []].flat()
  const below = (id: string) => (data.held.get(id) ?? []).map((item) => item.id)
  /** Links between memories count in both directions, whichever of the two names the other. */
  const near = $derived.by(() => {
    const near = new Map<string, Set<string>>()
    const add = (a: string, b: string) => (near.get(a) ?? near.set(a, new Set()).get(a)!).add(b)
    for (const [id, all] of Object.entries(data.links)) for (const other of all) if (data.memoryById.has(other)) add(id, other), add(other, id)
    return near
  })
  const linked = (id: string) => [...(near.get(id) ?? [])]
  const chain = $derived(by === 'order' ? longest(items.filter((item) => !finished(item))) : [])
  const onChain = $derived(route.ask('chain') === 'yes' && by === 'order')
  const none = new Set<string>()
  const before = $derived(picked && kind === 'task' ? reach(picked, by === 'order' ? needs : above) : none)
  const behind = $derived(picked && kind === 'task' ? reach(picked, by === 'order' ? after : below) : none)
  const lit = $derived.by(() => {
    if (onChain) return new Set(chain)
    if (!picked) return null
    return kind === 'memory' ? new Set([picked, ...linked(picked)]) : new Set([...before, ...behind])
  })

  const dot = (item: Item): Dot => card({
    id: item.id,
    w: 220,
    h: 62,
    title: item.title,
    // On a phone the kind of it stands in the sheet.
    sub: `${item.id}${phone.current ? '' : `  ${item.kind}`}${item.priority === null ? '' : `  P${item.priority}`}`,
    state: stage(item),
    weight: (item.kind === 'epic' ? 100 : 0) + (data.after.get(item.id)?.length ?? 0) * 10 + (5 - (item.priority ?? 5)),
    group: item.place ?? '',
    step: onChain && chain.includes(item.id) ? chain.indexOf(item.id) + 1 : undefined,
  })
  /** Where a phone begins: at what is in work and holds up the most, or at the epic that it stands in. */
  const start = $derived.by(() => {
    if (!phone.current) return null
    if (kind === 'memory') return nodes.toSorted((a, b) => (b.weight ?? 0) - (a.weight ?? 0))[0]?.id ?? ''
    const ids = new Set(nodes.map((node) => node.id))
    const held = (item: Item) => reach(item.id, by === 'order' ? after : below).size
    const busy = items.filter((item) => ids.has(item.id) && item.state === 'claimed')
    const work = by === 'order' ? busy : [...new Set(busy.flatMap((item) => data.byId.get(item.place ?? '') ?? item))].filter((item) => ids.has(item.id))
    return (work.length ? work : items.filter((item) => ids.has(item.id))).map((item) => [held(item), item.id] as const).sort((a, b) => b[0] - a[0])[0]?.[1] ?? ''
  })
  let covered = $state(0)
  const row = (id: string) => ({ thing: `${kind}:${id}`, name: kind === 'memory' ? (data.memoryById.get(id)?.text.split('\n')[0] ?? id) : (data.byId.get(id)?.title ?? id), state: kind === 'memory' ? 'thing' : data.byId.has(id) ? stage(data.byId.get(id)!) : 'unknown' })
  const joined = $derived.by(() => {
    if (kind === 'memory') return [{ name: 'Linked to', all: linked(picked).map(row) }]
    const order = (ids: string[]) => ids.map(row).sort((a, b) => Number(['completed', 'closed', 'fresh'].includes(a.state)) - Number(['completed', 'closed', 'fresh'].includes(b.state)))
    const place = { name: 'Stands in', all: order(above(picked)) }
    return by === 'place' ? [place, { name: 'Holds', all: order(below(picked)) }] : [place, { name: 'Waits for', all: order(needs(picked)) }, { name: 'Makes possible', all: order(after(picked)) }]
  })
  const shown = $derived.by(() => {
    // Items of other projects that this one waits for are shown too, or the link would lead nowhere.
    const ids = new Set(items.map((item) => item.id))
    const others = by === 'order' ? items.flatMap((item) => item.needs).filter((id) => !ids.has(id)).map((id) => data.byId.get(id)) : []
    const all = [...items, ...new Set(others.filter((item): item is Item => !!item && shows(item)))]
    const chosen = only ? all.filter((item) => before.has(item.id) || behind.has(item.id)) : all
    if (by !== 'order' || !hidden.has('alone')) return chosen
    return chosen.filter((item) => linkedTo.has(item.id) || item.id === picked)
  })
  const roots = $derived.by(() => {
    if (by !== 'order' || only) return { epics: [], links: [] }
    const roots = epicLinks(shown, data.byId, rootLast)
    // A project with no visible dependency still has its root, even when 'alone' hides all its work.
    const represented = new Set(shown.map((item) => item.project))
    for (const item of items) if (!represented.has(item.project) && item.kind === 'epic' && !item.place) roots.epics.push(item)
    return roots
  })
  const nodes = $derived.by((): Dot[] => {
    if (kind === 'memory') {
      const place = project === 'all' ? '' : project
      return data.memories
        .filter((memory) => (!place || memory.place === place) && (near.has(memory.id) || memory.id === picked) && (!only || lit!.has(memory.id)))
        .map((memory) => {
          const links = linked(memory.id).length
          const d = Math.min(30, 7 + 3 * Math.sqrt(links))
          return card({ id: memory.id, w: d, h: d, sub: phone.current ? memory.id : undefined, title: memory.text.split('\n')[0], state: 'thing', weight: links })
        })
    }
    return [...shown, ...roots.epics].map(dot)
  })
  /** What is shown and has a line to something that is shown; the rest is only counted until one asks for it. */
  const linkedTo = $derived.by(() => {
    const ids = new Set(items.map((item) => item.id))
    const found = new Set<string>()
    for (const { id, needs } of items)
      for (const need of needs) if (ids.has(need) || (data.byId.has(need) && shows(data.byId.get(need)!))) found.add(id), found.add(need)
    return found
  })
  const alone = $derived(items.filter((item) => !linkedTo.has(item.id)).length)
  const lines = $derived.by((): Line[] => {
    const ids = new Set((by === 'order' ? shown : nodes).map((node) => node.id))
    if (kind === 'memory' && phone.current) return outward(nodes.map((node) => node.id), linked)
    if (kind === 'memory') return [...near].flatMap(([from, all]) => (ids.has(from) ? [...all].filter((other) => from < other && ids.has(other)).map((other) => ({ from, to: other })) : []))
    if (by === 'place') return nodes.flatMap(({ id }) => above(id).filter((up) => ids.has(up)).map((up) => ({ from: up, to: id })))
    const waits = shown.flatMap(({ id, needs }) => needs.filter((need) => ids.has(need)).map((need) => ({ from: need, to: id, dashed: !finished(data.byId.get(need)!) })))
    return [...waits, ...roots.links.map((link) => ({ ...link, epic: true }))]
  })
  /** On a phone what has the most links stands above what is linked to it, step by step; each link once. */
  function outward(ids: string[], next: (id: string) => string[]): Line[] {
    const shown = new Set(ids)
    const met = new Map<string, number>()
    const many = ids.map((id) => ({ id, n: next(id).length })).sort((a, b) => b.n - a.n)
    for (const { id } of many) {
      if (met.has(id)) continue
      const row = [id]
      met.set(id, met.size)
      for (const one of row) for (const other of next(one)) if (shown.has(other) && !met.has(other)) met.set(other, met.size), row.push(other)
    }
    return ids.flatMap((from) => next(from).filter((to) => shown.has(to) && met.get(from)! < met.get(to)!).map((to) => ({ from, to })))
  }
  const lineOf = (id: string) => (kind === 'memory' ? write.memory(data.memoryById.get(id)!) : write.task(data.byId.get(id)!))
  const named = () => nodes.map((node) => lineOf(node.id))
  const thing = (name: string) => (split(name)[0] === kind ? split(name)[1] : null)
  const away = $derived(kind === 'memory' ? data.memoriesAway : data.tasksAway)
  const has = $derived(kind === 'memory' ? data.has.memories : data.has.tasks)

  const groups = $derived.by((): Group[] => {
    return [{ name: 'Three graphs', parts: Object.entries(graphs).map(([key, { name }]) => ({
      key, name, on: by === key, pick: () => route.go(to('graph', { by: key === 'order' ? '' : key, project })),
    })) }]
  })
  /** What each graph is for, and what is drawn in it. */
  type Drawn = [says: string, colour: string, shape: 'line' | 'dashed' | 'dotted' | 'dot']
  const graphs: Record<string, { name: string; asks: string; key: Drawn[] }> = $derived({
    order: {
      name: 'What waits for what', asks: 'What has to be finished before what',
      key: [[phone.current ? 'from above, what comes first, to what waits for it' : 'from the left, what comes first, to what waits for it', 'ink-3', 'line'], ['still to be waited for', 'ink-3', 'dashed'], [rootLast ? 'leads to its epic' : 'from its epic', 'steel', 'dotted'], ['hangs on the chosen one', 'ember', 'line']],
    },
    place: {
      name: 'What belongs to what', asks: 'Which epic holds which work',
      key: [[phone.current ? 'from an epic, above, to what it holds' : 'from an epic, on the left, to what it holds', 'ink-3', 'line'], ['hangs on the chosen one', 'ember', 'line']],
    },
    memories: {
      name: 'Linked memories', asks: 'Which memories are linked with each other',
      key: [...(phone.current ? [] : [['a memory, larger the more links it has', 'ink-3', 'dot'] as Drawn]), ['a link, the same in both directions', 'ink-3', 'line'], ['the chosen one and its links', 'ember', 'line']],
    },
  })
  const about = $derived(graphs[by] ?? graphs.order)
  function follow() {
    route.set({ chain: onChain ? '' : 'yes' })
    if (onChain) graph?.show(chain)
  }
  /** The place in the chain of the item that is chosen, from 1; none is 0. */
  const step = $derived(onChain ? chain.indexOf(picked) + 1 : 0)
  const walk = (by: number) => {
    const next = chain[Math.max(0, Math.min(chain.length - 1, step ? step - 1 + by : 0))]
    if (next && next !== picked) route.open(`task:${next}`, null, false)
  }
</script>

{#snippet facts()}
      <div class="facts bar">
        <Choice of={kind === 'memory' ? places() : projects()} all="all" every={kind === 'memory' ? 'All memories' : 'All projects'} />
        <h2>{about.asks}</h2>
        <p class="quiet"><Num of={nodes.length} /> {kind === 'memory' ? 'linked memories' : nodes.length === 1 ? 'item' : 'items'} shown, {many(lines.length - roots.links.length, 'link')}{#if roots.links.length}{` + ${many(roots.links.length, 'epic link')}`}{/if}</p>
        <Copy all={named} n={nodes.length} says="{kind === 'memory' ? 'linked memories' : 'items'} in the graph{picked && only ? `, all that hangs on ${picked}` : ''}" />
        {#if by === 'order'}<div class="bar walk">
          <div class="bar" role="group" aria-label="Root epic">
            <button class="pill tight" aria-pressed={!rootLast} onclick={() => placeRoot(false)}><span aria-hidden="true">{phone.current ? '↑' : '←'}</span>{phone.current ? 'Root at top' : 'Root on left'}</button>
            <button class="pill tight" aria-pressed={rootLast} onclick={() => placeRoot(true)}>{phone.current ? 'Root at bottom' : 'Root on right'}<span aria-hidden="true">{phone.current ? '↓' : '→'}</span></button>
          </div>
          {#if chain.length > 1}<button class="pill tight" aria-pressed={onChain} onclick={follow}>Longest open chain, {chain.length} steps</button>{/if}
          {#if onChain}
            <button class="pill tight" disabled={step < 2} onclick={() => walk(-1)}>Step before</button>
            <span class="small steps">{step ? `step ${step} of ${chain.length}` : 'step by step'}</span>
            <button class="pill tight" disabled={step === chain.length} onclick={() => walk(1)}>{step ? 'Next step' : 'First step'}</button>
          {/if}
          {#if picked}<button class="pill tight" aria-pressed={only} onclick={() => route.set({ only: only ? '' : 'yes' })}>Only what hangs on the chosen one</button>{/if}
        </div>{:else if picked && kind === 'task'}<button class="pill tight push" aria-pressed={only} onclick={() => route.set({ only: only ? '' : 'yes' })}>Only what hangs on the chosen one</button>{/if}
        <div class="legend">
          {#if kind === 'task'}<States of={states} usual={USUAL} />{/if}
          <Key of={about.key} />
          <Again />
        </div>
      </div>
{/snippet}

<div class="view">
  <Side name="Graph" {groups}>{#snippet children()}{#if phone.current && has && !away}{@render facts()}{/if}{/snippet}</Side>
  <section class="card picture">
    {#if has && !away}
      {#if !phone.current}{@render facts()}{/if}
    {/if}
    {#if nodes.length}
      {#key by === 'order' ? rootLast : by}
        <Graph bind:this={graph} by={[by, project, [...hidden], only && picked].join(' ')} {nodes} {lines} {lit} {picked} {thing} {lineOf} thingOf={(id) => `${kind}:${id}`} round={kind === 'memory' && !phone.current} kind={kind === 'memory' ? 'web' : by === 'place' ? 'tree' : 'order'}
          rootLast={by === 'order' && rootLast} near={start} under={picked && phone.current ? covered : 0}
          onpick={(id, from) => (id ? route.open(`${kind}:${id}`, from, false) : route.back(0))} />
      {/key}
      {#if phone.current && picked}<Near id={picked} title={row(picked).name} state={row(picked).state} go={(thing) => route.open(thing, null, false)} groups={joined} empty={by === 'order' ? 'It waits for nothing and nothing waits for it.' : undefined} bind:height={covered} />{/if}
    {:else}
      <Nothing kind={away ? 'failed' : has ? 'empty' : 'loading'} says={away ?? (has ? (every.length ? 'All that is here is hidden. A click on a state above shows it.' : 'There is nothing to draw here yet.') : `Asking ${kind === 'memory' ? 'tabula' : 'pensum'}`)} />
    {/if}
  </section>
</div>

<style>
  .picture {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    background: var(--well);
  }
  .picture > :global(.graph) {
    flex: 1;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 16px;
    padding: 12px 20px;
    border-bottom: 1px solid var(--line);
  }
  .steps {
    min-width: 84px;
    text-align: center;
  }
  /* A row of its own, so that no button moves away from the hand when the panel opens. */
  .walk {
    flex: 1 0 100%;
    min-height: 28px;
  }
  .legend {
    display: flex;
    flex: 1 0 100%;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 20px;
  }
  .legend > :global(.key) {
    margin: 0;
  }
</style>
