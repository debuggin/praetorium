<script lang="ts">
  // From any thing outward: what it hangs on, by which name, and how many stand at either end. A click on a node opens
  // its neighbours beside it.
  import { data, stage, titleOf } from '../lib/data.svelte.ts'
  import { reach } from '../lib/chain.ts'
  import { linksOf, type Known, type Link } from '../lib/objects.ts'
  import { lineFor } from '../lib/named.svelte.ts'
  import { route, split, to } from '../lib/route.svelte.ts'
  import { line, many } from '../lib/words.ts'
  import Copy from '../parts/Copy.svelte'
  import Graph, { type Dot, type Line } from '../parts/Graph.svelte'
  import Kinds from '../parts/Kinds.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import States from '../parts/States.svelte'
  import Side, { type Group } from '../parts/Side.svelte'

  /** So many of one kind of link are shown at first, and so many more with each click. */
  const [FIRST, MORE] = [5, 15]
  const first = $derived.by(() => {
    const busy = data.live.find((agent) => agent.state === 'running' && data.claimedBy.has(agent.id)) ?? data.live[0]
    return busy ? `agent:${busy.id}` : data.projects.length ? `project:${data.projects[0]}` : ''
  })
  // What it begins with stands in the address, or it would be another when another agent is at work.
  $effect(() => {
    if (!route.ask('from') && first) route.settle({ from: first })
  })
  const from = $derived(route.ask('from'))
  const opened = $derived([from, ...route.ask('open').split('~').filter(Boolean).map(decodeURIComponent)])
  const picked = $derived(route.last || from)

  const known: Known = { agents: new Map(), calls: new Map() }
  /** The links of all that is opened. They are taken together when all are there, so that the graph changes once. */
  let links = $state.raw(new Map<string, Link[]>())
  let wrong = $state('')
  /** Of which links more were asked for, and how many. */
  const most = $derived(new Map(route.ask('more').split('~').filter(Boolean).map((one) => [decodeURIComponent(one.split('*')[0]), Number(one.split('*')[1])] as const)))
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
  const hidden = $derived(route.hides())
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
    const hides = (thing: string) => hidden.has(split(thing)[0]) && !opened.includes(thing)
    return { every: [...things], things: [...things].filter((thing) => !hides(thing)), lines: [...lines.values()].filter((link) => !hides(link.from) && !hides(link.to)), rest }
  })
  const names: Record<string, string> = { project: 'projects', task: 'items', memory: 'memories', agent: 'agents', call: 'calls', code: 'code' }
  const kinds = $derived([...Map.groupBy(shown.every.filter((thing) => !opened.includes(thing)), (thing) => split(thing)[0])].map(([kind, all]) => ({ state: kind, name: names[kind], n: all.length })))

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
  const lineOf = (thing: string) => lineFor(thing, known)
  const nodes = $derived.by((): Dot[] => {
    void links
    const things = shown.things.map((thing) => ({ id: thing, w: 280, h: 62, ...about(thing), weight: thing === from ? 9 : 1 }))
    return [...things, ...shown.rest.map(({ id, left }) => ({ id: `more ${id}`, w: 280, h: 30, title: `${left} more`, state: 'waiting' }))]
  })
  // What holds, comes before or is rested on stands left of what hangs on it.
  const lines = $derived.by((): Line[] => [
    ...shown.lines.map(({ name, from, to, ends, via }) => ({ from: to, to: from, back: true, name: via ? `${name}, from ${via}` : name, dashed: !!via, ends: ends.toReversed().map((n) => (n ? String(n) : '?')) as [string, string] })),
    ...shown.rest.map(({ id, thing, name, out }) => (out ? { from: `more ${id}`, to: thing, name, back: true, dashed: true } : { from: thing, to: `more ${id}`, name, back: true, dashed: true })),
  ])
  const spell = (things: string[]) => things.map(encodeURIComponent).join('~')
  /** What stays opened without one: all that still hangs on the beginning. */
  function still(without: string) {
    const rest = opened.filter((thing) => thing !== without)
    const reached = reach(from, (thing) => (links.get(thing) ?? []).map((link) => other(link, thing)).filter((next) => rest.includes(next)))
    return rest.slice(1).filter((thing) => reached.has(thing))
  }
  function pick(id: string, box: Parameters<typeof route.open>[1]) {
    if (!id) return route.back(0)
    if (id.startsWith('more ')) {
      const key = id.slice(5)
      const more = [...new Map(most).set(key, (most.get(key) ?? FIRST) + MORE)]
      return route.set({ more: more.map(([key, n]) => `${encodeURIComponent(key)}*${n}`).join('~') })
    }
    // A second click on the chosen one folds it away again, with what was opened only from there.
    if (id === route.last) return id === from ? route.back(0) : route.set({ open: spell(still(id)) }, true, [])
    route.open(id, box, false, { words: { open: spell(opened.includes(id) ? opened.slice(1) : [...opened.slice(1), id]) } })
  }
  const groups = $derived.by((): Group[] => {
    const start = (thing: string) => () => route.go(to('objects', { from: thing }))
    const agents = data.live.filter((agent) => agent.state === 'running').slice(0, 6).map((agent) => ({ key: agent.id, name: titleOf(agent), state: agent.state, on: from === `agent:${agent.id}`, pick: start(`agent:${agent.id}`) }))
    return [{ name: 'Start from a project', parts: data.projects.map((name) => ({ key: name, name, on: from === `project:${name}`, pick: start(`project:${name}`) })) }, { name: 'Or from an agent at work', parts: agents }]
  })
</script>

<div class="view">
  <Side name="Objects" {groups}>{#snippet first()}<h2 class="small quiet kinds">All kinds and their links</h2><Kinds />{/snippet}</Side>
  <section class="card picture">
    {#if nodes.length}
      <div class="facts bar">
        <p><b>{about(from).title}</b> <span class="quiet">and what hangs on it: {many(shown.things.length, 'object')}, {many(shown.lines.length, 'link')}</span></p>
        <Copy all={() => shown.things.map(lineOf)} n={shown.things.length} says="things around {split(from)[1]}" />
        <States of={kinds} />
        <span class="small quiet push">A click opens what hangs on a node, a second one folds it away. Dashed is what it has from the one above it.</span>
      </div>
      <Graph by={[from, route.ask('open'), route.ask('more'), route.ask('hide'), links.size].join(' ')} {nodes} {lines} kind="layers" {picked} thing={(name) => name} thingOf={(id) => (id.startsWith('more ') ? '' : id)} {lineOf} onpick={pick} />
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
    padding: 12px 20px;
    border-bottom: 1px solid var(--line);
  }
  b {
    font-weight: 500;
  }
  .kinds {
    padding: 6px 8px 0;
  }
</style>
