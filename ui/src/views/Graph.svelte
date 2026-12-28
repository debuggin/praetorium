<script lang="ts">
  // The tasks and the memories as graphs.
  import { longest, reach } from '../lib/chain.ts'
  import { inChosen, places, projects, settleProject } from '../lib/chosen.svelte.ts'
  import { data, finished, stage, type Item } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { route, split, to } from '../lib/route.svelte.ts'
  import { many } from '../lib/words.ts'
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

  const dot = (item: Item): Dot => ({
    id: item.id,
    w: item.kind === 'epic' ? 250 : 220,
    h: 62,
    title: item.title,
    sub: `${item.id}  ${item.kind}${item.priority === null ? '' : `  P${item.priority}`}`,
    state: stage(item),
    weight: (item.kind === 'epic' ? 100 : 0) + (data.after.get(item.id)?.length ?? 0) * 10 + (5 - (item.priority ?? 5)),
    group: item.place ?? '',
    step: onChain && chain.includes(item.id) ? chain.indexOf(item.id) + 1 : undefined,
  })
  const nodes = $derived.by((): Dot[] => {
    if (kind === 'memory') {
      const place = project === 'all' ? '' : project
      return data.memories
        .filter((memory) => (!place || memory.place === place) && (near.has(memory.id) || memory.id === picked) && (!only || lit!.has(memory.id)))
        .map((memory) => {
          const links = linked(memory.id).length
          const d = Math.min(30, 7 + 3 * Math.sqrt(links))
          return { id: memory.id, w: d, h: d, title: memory.text.split('\n')[0], state: 'thing', weight: links }
        })
    }
    // Items of other projects that this one waits for are shown too, or the link would lead nowhere.
    const ids = new Set(items.map((item) => item.id))
    const others = by === 'order' ? items.flatMap((item) => item.needs).filter((id) => !ids.has(id)).map((id) => data.byId.get(id)) : []
    const all = [...items, ...new Set(others.filter((item): item is Item => !!item && shows(item)))]
    return all.filter((item) => !only || before.has(item.id) || behind.has(item.id)).filter((item) => !hidden.has('alone') || by !== 'order' || linkedTo.has(item.id) || item.id === picked).map(dot)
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
    const ids = new Set(nodes.map((node) => node.id))
    if (kind === 'memory') return [...near].flatMap(([from, all]) => (ids.has(from) ? [...all].filter((other) => from < other && ids.has(other)).map((other) => ({ from, to: other })) : []))
    if (by === 'place') return nodes.flatMap(({ id }) => above(id).filter((up) => ids.has(up)).map((up) => ({ from: up, to: id })))
    return nodes.flatMap(({ id }) => needs(id).filter((need) => ids.has(need)).map((need) => ({ from: need, to: id, dashed: !finished(data.byId.get(need)!) })))
  })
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
  type Drawn = [says: string, colour: string, shape: 'line' | 'dashed' | 'dot']
  const graphs: Record<string, { name: string; asks: string; key: Drawn[] }> = {
    order: {
      name: 'What waits for what', asks: 'What has to be finished before what',
      key: [['from the left, what comes first, to what waits for it', 'ink-3', 'line'], ['still to be waited for', 'ink-3', 'dashed'], ['hangs on the chosen one', 'ember', 'line']],
    },
    place: {
      name: 'What belongs to what', asks: 'Which epic holds which work',
      key: [['from an epic, on the left, to what it holds', 'ink-3', 'line'], ['hangs on the chosen one', 'ember', 'line']],
    },
    memories: {
      name: 'Linked memories', asks: 'Which memories are linked with each other',
      key: [['a memory, larger the more links it has', 'ink-3', 'dot'], ['a link, the same in both directions', 'ink-3', 'line'], ['the chosen one and its links', 'ember', 'line']],
    },
  }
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

<div class="view">
  <Side name="Graph" {groups} />
  <section class="card picture">
    {#if has && !away}
      <div class="facts bar">
        <Choice of={kind === 'memory' ? places() : projects()} all="all" every={kind === 'memory' ? 'All memories' : 'All projects'} />
        <h2>{about.asks}</h2>
        <p class="quiet"><Num of={nodes.length} /> {kind === 'memory' ? 'linked memories' : 'items'} shown, {many(lines.length, 'link')}</p>
        <Copy all={named} n={nodes.length} says="{kind === 'memory' ? 'linked memories' : 'items'} in the graph{picked && only ? `, all that hangs on ${picked}` : ''}" />
                {#if by === 'order'}<div class="bar walk">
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
        </div>
      </div>
    {/if}
    {#if nodes.length}
      {#key by}
        <Graph bind:this={graph} by={[by, project, [...hidden], only && picked].join(' ')} {nodes} {lines} {lit} {picked} {thing} {lineOf} thingOf={(id) => `${kind}:${id}`} round={kind === 'memory'} kind={kind === 'memory' ? 'web' : by === 'place' ? 'tree' : 'layers'}
          onpick={(id, from) => (id ? route.open(`${kind}:${id}`, from, false) : route.back(0))} />
      {/key}
    {:else}
      <Nothing kind={away ? 'failed' : has ? 'empty' : 'loading'} says={away ?? (has ? (every.length ? 'All that is here is hidden. A click on a state above shows it.' : 'There is nothing to draw here yet.') : `Asking ${kind === 'memory' ? 'tabula' : 'pensum'}`)} />
    {/if}
  </section>
</div>

<style>
  .picture {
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
