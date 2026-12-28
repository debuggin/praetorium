<script lang="ts">
  // From any thing outward: what it hangs on, by which name, and how many stand at either end. A click on a node opens
  // its neighbours beside it.
  import { data, stage, titleOf } from '../lib/data.svelte.ts'
  import { linksOf, type Known, type Link } from '../lib/objects.ts'
  import { write } from '../lib/reference.ts'
  import { route, split, to } from '../lib/route.svelte.ts'
  import { line, many } from '../lib/words.ts'
  import Copy from '../parts/Copy.svelte'
  import Graph, { type Dot, type Line } from '../parts/Graph.svelte'
  import Kinds from '../parts/Kinds.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Side, { type Group } from '../parts/Side.svelte'

  /** So many of one kind of link are shown at first, and so many more with each click. */
  const [FIRST, MORE] = [5, 15]
  const first = $derived.by(() => {
    const busy = data.live.find((agent) => agent.state === 'running' && data.claimedBy.has(agent.id)) ?? data.live[0]
    return busy ? `agent:${busy.id}` : data.projects.length ? `project:${data.projects[0]}` : ''
  })
  const from = $derived(route.ask('from') || first)
  const opened = $derived([from, ...route.ask('open').split('~').filter(Boolean).map(decodeURIComponent)])
  const picked = $derived(route.last || from)

  const known: Known = { agents: new Map(), calls: new Map() }
  let links = $state.raw(new Map<string, Link[]>())
  let wrong = $state('')
  let most = $state.raw(new Map<string, number>())
  $effect(() => {
    void data.agents
    void data.calls
    const wanted = opened.filter(Boolean)
    let stale = false
    Promise.all(wanted.map(async (thing) => [thing, await linksOf(thing, known)] as const)).then(
      (all) => stale || ((links = new Map(all)), (wrong = '')),
      (e) => stale || (wrong = e.message),
    )
    return () => void (stale = true)
  })

  const other = (link: Link, thing: string) => (link.from === thing ? link.to : link.from)
  const shown = $derived.by(() => {
    const things = new Set(opened.filter((thing) => links.has(thing)))
    const lines = new Map<string, Link>()
    const rest: { id: string; thing: string; name: string; out: boolean; left: number }[] = []
    for (const [thing, all] of links) {
      for (const [key, group] of Map.groupBy(all, (link) => `${link.name} ${link.from === thing}`)) {
        const id = `${thing} ${key}`
        const n = most.get(id) ?? FIRST
        // What is there already is linked in any case.
        group.forEach((link, at) => {
          if (at < n) things.add(other(link, thing))
          if (at < n || things.has(other(link, thing))) lines.set(`${link.from}>${link.name}>${link.to}`, link)
        })
        if (group.length > n) rest.push({ id, thing, name: group[0].name, out: group[0].from === thing, left: group.length - n })
      }
    }
    return { things: [...things], lines: [...lines.values()], rest }
  })

  function about(thing: string): { title: string; sub: string; state: string } {
    const [kind, id] = split(thing)
    if (kind === 'task') {
      const item = data.byId.get(id)
      return { title: item?.title ?? id, sub: `${id}  ${item?.kind ?? 'item'}`, state: item ? stage(item) : 'unknown' }
    }
    if (kind === 'memory') return { title: line(data.memoryById.get(id)?.text).slice(0, 120) || id, sub: `${id}  memory`, state: 'thing' }
    if (kind === 'agent') {
      const agent = data.liveById.get(id) ?? known.agents.get(id)
      return { title: agent ? titleOf(agent) : id, sub: `${id.split('/').at(-1)!.slice(0, 8)}  agent`, state: agent?.state ?? 'unknown' }
    }
    if (kind === 'call') {
      const call = known.calls.get(id)
      return { title: call ? `${call.tool} ${call.name}` : `call ${id}`, sub: `${id}  call`, state: call ? (call.outcome === 'open' ? 'unanswered' : call.outcome) : 'unknown' }
    }
    if (kind === 'code') return { title: id.split('#')[1].split(':')[0], sub: `code  ${id.split('#')[0].split('/').at(-1)}`, state: 'thing' }
    return { title: id, sub: 'project', state: 'thing' }
  }
  function lineOf(thing: string) {
    const [kind, id] = split(thing)
    const agent = data.liveById.get(id) ?? known.agents.get(id)
    if (kind === 'task' && data.byId.has(id)) return write.task(data.byId.get(id)!)
    if (kind === 'memory' && data.memoryById.has(id)) return write.memory(data.memoryById.get(id)!)
    if (kind === 'agent' && agent) return write.agent(agent)
    if (kind === 'call' && known.calls.has(id)) return write.call(known.calls.get(id)!)
    if (kind === 'project') return write.project(id)
    return id
  }
  const nodes = $derived.by((): Dot[] => {
    void links
    const things = shown.things.map((thing) => ({ id: thing, w: 220, h: 46, ...about(thing), weight: thing === from ? 9 : 1 }))
    return [...things, ...shown.rest.map(({ id, left }) => ({ id: `more ${id}`, w: 220, h: 30, title: `${left} more`, state: 'waiting' }))]
  })
  // What holds, comes before or is rested on stands left of what hangs on it.
  const lines = $derived.by((): Line[] => [
    ...shown.lines.map(({ name, from, to, ends, via }) => ({ from: to, to: from, name: via ? `${name}, from ${via}` : name, dashed: !!via, ends: ends.toReversed().map((n) => (n ? String(n) : '?')) as [string, string] })),
    ...shown.rest.map(({ id, thing, name, out }) => (out ? { from: `more ${id}`, to: thing, name, dashed: true } : { from: thing, to: `more ${id}`, name, dashed: true })),
  ])
  function pick(id: string, box: Parameters<typeof route.open>[1]) {
    if (!id) return route.back(0)
    if (id.startsWith('more ')) {
      const key = id.slice(5)
      most = new Map(most).set(key, (most.get(key) ?? FIRST) + MORE)
      return
    }
    if (!opened.includes(id)) route.set({ from, open: [...opened.slice(1), id].map(encodeURIComponent).join('~') })
    route.open(id, box, false)
  }
  const groups = $derived.by((): Group[] => {
    const start = (thing: string) => () => route.go(to('objects', { from: thing }))
    const agents = data.live.filter((agent) => agent.state === 'running').slice(0, 9).map((agent) => ({ key: agent.id, name: titleOf(agent), state: agent.state, on: from === `agent:${agent.id}`, pick: start(`agent:${agent.id}`) }))
    return [{ name: 'Start from a project', parts: data.projects.map((name) => ({ key: name, name, on: from === `project:${name}`, pick: start(`project:${name}`) })) }, { name: 'Or from an agent at work', parts: agents }]
  })
</script>

<div class="view">
  <Side name="Objects" {groups}><h2 class="small quiet kinds">All kinds and their links</h2><Kinds /></Side>
  <section class="card picture">
    {#if nodes.length}
      <div class="facts bar">
        <p><b>{about(from).title}</b> <span class="quiet">and what hangs on it: {many(shown.things.length, 'object')}, {many(shown.lines.length, 'link')}</span></p>
        <Copy all={() => shown.things.map(lineOf)} n={shown.things.length} says="things around {split(from)[1]}" />
        <span class="small quiet push">A click opens a node's neighbours. Dashed is what it has from the one above it.</span>
      </div>
      <Graph {nodes} {lines} kind="layers" {picked} thing={(name) => name} thingOf={(id) => (id.startsWith('more ') ? '' : id)} {lineOf} onpick={pick} />
    {:else}
      <Nothing kind={wrong ? 'failed' : data.has.agents && data.has.tasks && !from ? 'empty' : 'loading'} says={wrong || (from ? 'Gathering its links' : 'There is nothing to start from yet: no project and no agent is known.')} />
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
    padding: 12px 18px;
    border-bottom: 1px solid var(--line);
  }
  b {
    font-weight: 500;
  }
  .kinds {
    padding: 18px 8px 0;
  }
</style>
