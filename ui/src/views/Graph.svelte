<script lang="ts">
  // The tasks and the memories as graphs.
  import { longest, reach } from '../lib/chain.ts'
  import { projects, settleProject } from '../lib/chosen.svelte.ts'
  import { data, finished, stage, type Item } from '../lib/data.svelte.ts'
  import { look } from '../lib/heat.ts'
  import { write } from '../lib/reference.ts'
  import { route, split, to } from '../lib/route.svelte.ts'
  import { many } from '../lib/words.ts'
  import Copy from '../parts/Copy.svelte'
  import Glyph from '../parts/Glyph.svelte'
  import Graph, { type Dot, type Line } from '../parts/Graph.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Num from '../parts/Num.svelte'
  import Side, { type Group } from '../parts/Side.svelte'

  settleProject()
  let graph = $state<Graph>()
  const by = $derived(route.ask('by') || 'order')
  const kind = $derived(by === 'memories' ? 'memory' : 'task')
  const project = $derived(route.ask('project'))
  const withFinished = $derived(route.ask('finished') === 'yes')
  /** The last thing of the way that this graph can show. */
  const picked = $derived(route.way.map(split).findLast(([own]) => own === kind)?.[1] ?? '')
  const only = $derived(route.ask('only') === 'yes' && !!picked)
  const items = $derived(data.tasks.filter((item) => item.project === project && (withFinished || !finished(item) || item.id === picked)))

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
    h: 46,
    title: item.title,
    sub: `${item.id}  ${item.kind}${item.priority === null ? '' : `  P${item.priority}`}`,
    state: stage(item),
    weight: (item.kind === 'epic' ? 100 : 0) + (data.after.get(item.id)?.length ?? 0) * 10 + (5 - (item.priority ?? 5)),
    group: item.place ?? '',
  })
  const nodes = $derived.by((): Dot[] => {
    if (kind === 'memory') {
      const place = route.ask('place')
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
    const all = [...items, ...new Set(others.filter((item): item is Item => !!item && (withFinished || !finished(item))))]
    return all.filter((item) => !only || before.has(item.id) || behind.has(item.id)).map(dot)
  })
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
  const states = $derived(['claimed', 'open', 'waiting', ...(withFinished ? ['fresh', 'completed', 'closed'] : [])])

  const groups = $derived.by((): Group[] => {
    const ways = [['order', 'What waits for what'], ['place', 'What stands in what'], ['memories', 'Memories']].map(([key, name]) => ({
      key, name, on: by === key, pick: () => route.go(to('graph', { by: key === 'order' ? '' : key, project })),
    }))
    if (kind === 'task') {
      const finishedToo = { key: 'finished', name: 'Finished ones too', on: withFinished, pick: () => route.set({ finished: withFinished ? '' : 'yes' }) }
      return [{ parts: ways }, projects(), { name: 'Show', parts: [finishedToo] }]
    }
    const places = [...Map.groupBy(data.memories, (memory) => memory.place)].sort((a, b) => b[1].length - a[1].length)
    const every = { key: '', name: 'Everywhere', count: data.memories.length, on: !route.ask('place'), pick: () => route.set({ place: '' }) }
    return [{ parts: ways }, { name: 'Where they hold', parts: [every, ...places.map(([place, all]) => ({ key: place, name: place, count: all.length, on: route.ask('place') === place, pick: () => route.set({ place }) }))] }]
  })
  function follow() {
    route.set({ chain: onChain ? '' : 'yes' })
    if (onChain) graph?.show(chain[chain.length >> 1], 0.5)
  }
</script>

<div class="view">
  <Side name="Graph" {groups} />
  <section class="card picture">
    {#if nodes.length}
      <div class="facts bar">
        <span class="number"><Num of={nodes.length} /></span>
        <Copy all={named} n={nodes.length} says="{kind === 'memory' ? 'linked memories' : 'items'} in the graph{picked && only ? `, all that hangs on ${picked}` : ''}" />
        <p class="quiet">{kind === 'memory' ? 'memories that are linked' : 'items'}, {many(lines.length, 'link')}</p>
        {#if kind === 'task'}<div class="key small">{#each states as state (state)}<span><Glyph {state} />{look(state).word}</span>{/each}</div>{/if}
        <div class="bar push">
          {#if chain.length > 1}<button class="pill tight" aria-pressed={onChain} onclick={follow}>Longest open chain, {chain.length} steps</button>{/if}
          {#if picked}<button class="pill tight" aria-pressed={only} onclick={() => route.set({ only: only ? '' : 'yes' })}>Only what hangs on the chosen one</button>{/if}
        </div>
      </div>
      {#key by}
        <Graph bind:this={graph} by={[by, project, withFinished, route.ask('place'), only && picked].join(' ')} {nodes} {lines} {lit} {picked} {thing} {lineOf} thingOf={(id) => `${kind}:${id}`} round={kind === 'memory'} kind={kind === 'memory' ? 'web' : by === 'place' ? 'tree' : 'layers'}
          onpick={(id, from) => (id ? route.open(`${kind}:${id}`, from, false) : route.back(0))} />
      {/key}
    {:else}
      <Nothing kind={away ? 'failed' : has ? 'empty' : 'loading'} says={away ?? (has ? 'There is nothing to draw here yet.' : `Asking ${kind === 'memory' ? 'tabula' : 'pensum'}`)} />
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
    gap: 6px 14px;
    padding: 12px 18px;
    border-bottom: 1px solid var(--line);
  }
  .facts .number {
    font-size: 32px;
  }
  .key {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    color: var(--ink-2);
  }
  .key span {
    display: flex;
    align-items: center;
    gap: 5px;
  }
</style>
