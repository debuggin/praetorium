<script lang="ts">
  // From any thing outward: what it hangs on, by which name, and how many stand at either end. A click on a node opens
  // its neighbours beside it.
  import { data, get, stage, titleOf, type Agent, type Call } from '../lib/data.svelte.ts'
  import { isList, lists, ofAgent, ofCall, startsOf, type Start } from '../lib/begin.ts'
  import { reach } from '../lib/chain.ts'
  import { card } from '../lib/cards.ts'
  import { phone } from '../lib/phone.ts'
  import Near from '../parts/Near.svelte'
  import { linksOf, type Known, type Link } from '../lib/objects.ts'
  import { lineFor } from '../lib/named.svelte.ts'
  import { route, split, to } from '../lib/route.svelte.ts'
  import { capital, count, line, many } from '../lib/words.ts'
  import Copy from '../parts/Copy.svelte'
  import Graph, { type Dot, type Line } from '../parts/Graph.svelte'
  import Kinds from '../parts/Kinds.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import States from '../parts/States.svelte'
  import Side, { type Group } from '../parts/Side.svelte'

  let { pinned }: { pinned?: URLSearchParams } = $props()
  const ask = (key: string) => pinned ? pinned.get(key) ?? '' : route.ask(key)

  /** So many of one kind of link are shown at first, and so many more with each click. */
  const [FIRST, MORE] = [5, 15]
  const first = $derived.by(() => {
    const busy = data.live.find((agent) => agent.state === 'running' && data.claimedBy.has(agent.id)) ?? data.live[0]
    return busy ? `agent:${busy.id}` : data.projects.length ? `project:${data.projects[0]}` : ''
  })
  // What it begins with stands in the address, or it would be another when another agent is active.
  $effect(() => {
    if (!pinned && !ask('from') && first) route.settle({ from: first })
  })
  const from = $derived(ask('from'))
  const opened = $derived([from, ...ask('open').split('~').filter(Boolean).map(decodeURIComponent)])

  const known: Known = { agents: new Map(), calls: new Map() }
  /** What is drawn: the links of all that is opened, taken together when all are there. Until then the graph before it
      stands, so that it changes once and never shows a mixture of both. */
  let drawn = $state.raw({ opened: [] as string[], links: new Map<string, Link[]>() })
  const links = $derived(drawn.links)
  let wrong = $state('')
  /** Of which links more were asked for, and how many. */
  const most = $derived(new Map(ask('more').split('~').filter(Boolean).map((one) => [decodeURIComponent(one.split('*')[0]), Number(one.split('*')[1])] as const)))
  $effect(() => {
    void data.agents
    void data.calls
    // Without these what one begins from would stand there alone, and the picture would be drawn for it.
    if (!data.has.tasks || !data.has.memories) return
    const wanted = opened.filter(Boolean)
    let stale = false
    Promise.all(wanted.map(async (thing) => [thing, await linksOf(thing, known)] as const)).then(
      (all) => stale || ((drawn = { opened: wanted, links: new Map(all) }), (wrong = '')),
      (e) => stale || (wrong = e.message),
    )
    return () => void (stale = true)
  })

  const other = (link: Link, thing: string) => (link.from === thing ? link.to : link.from)
  const hidden = $derived(pinned ? new Set(ask('hide').split(',').filter(Boolean)) : route.hides())
  const shown = $derived.by(() => {
    const things = new Set(drawn.opened)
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
    const hides = (thing: string) => hidden.has(split(thing)[0]) && !drawn.opened.includes(thing)
    return { every: [...things], things: [...things].filter((thing) => !hides(thing)), lines: [...lines.values()].filter((link) => !hides(link.from) && !hides(link.to)), rest }
  })
  const picked = $derived([route.last, from].find((thing) => shown.things.includes(thing)) ?? drawn.opened[0] ?? '')
  const names: Record<string, string> = { project: 'projects', task: 'items', memory: 'memories', agent: 'agents', call: 'calls', code: 'code' }
  const kinds = $derived([...Map.groupBy(shown.every.filter((thing) => !drawn.opened.includes(thing)), (thing) => split(thing)[0])].map(([kind, all]) => ({ state: kind, name: names[kind], n: all.length })))

  function about(thing: string): { title: string; sub: string; state: string } {
    const [kind, id] = split(thing)
    if (kind === 'task') {
      const item = data.byId.get(id)
      return { title: item?.title ?? id, sub: `${id}  ${capital(item?.kind ?? 'item')}`, state: item ? stage(item) : 'unknown' }
    }
    if (kind === 'memory') return { title: line(data.memoryById.get(id)?.text).slice(0, 120) || id, sub: `${id}  Memory`, state: 'thing' }
    if (kind === 'agent') {
      const agent = data.liveById.get(id) ?? known.agents.get(id)
      return { title: agent ? titleOf(agent) : id, sub: `${id.split('/').at(-1)!.slice(0, 8)}  Agent`, state: agent?.state ?? 'unknown' }
    }
    if (kind === 'call') {
      const call = known.calls.get(id)
      return { title: call ? `${call.tool} ${call.name}` : `Call ${id}`, sub: `${id}  Call`, state: call?.outcome ?? 'unknown' }
    }
    if (kind === 'code') return { title: id.split('#')[1].split(':')[0], sub: `Code  ${id.split('#')[0].split('/').at(-1)}`, state: 'thing' }
    return { title: id, sub: 'Project', state: 'thing' }
  }
  /** On a phone what is chosen stands in the sheet from below, with all it is joined to by the names of the links. */
  const sheet = $derived(!pinned && phone.current && route.way.length && shown.things.includes(route.last) ? route.last : '')
  let covered = $state(0)
  const joined = $derived.by(() => {
    void links
    const all = Map.groupBy(links.get(sheet) ?? [], (link) => (link.from === sheet ? `It ${says[link.name] ?? link.name}` : `What ${says[link.name] ?? link.name} it`))
    return [...all].map(([name, all]) => ({ name, all: [...new Set(all.map((link) => other(link, sheet)))].map((thing) => ({ thing, name: about(thing).title, state: about(thing).state })) }))
  })
  const says: Record<string, string> = { 'claimed by': 'is assigned to', 'made by': 'was made by', 'started by': 'was started by', 'linked to': 'is linked to' }
  /** What a link is called in the picture; its name is a key in addresses. */
  const called = (name: string) => (name === 'claimed by' ? 'Assigned to' : capital(name))
  const lineOf = (thing: string) => lineFor(thing, known)
  const nodes = $derived.by((): Dot[] => {
    void links
    const things = shown.things.map((thing) => {
      const own = about(thing)
      // On a phone its id stands in the sheet.
      return card({ id: thing, w: 280, h: 62, ...own, sub: phone.current ? own.sub.split('  ').at(-1) : own.sub, weight: thing === drawn.opened[0] ? 9 : 1 })
    })
    return [...things, ...shown.rest.map(({ id, left }) => ({ id: `more ${id}`, w: 280, h: 30, title: `${left} more`, state: 'waiting' })).map((dot) => (phone.current ? { ...card(dot), sub: 'Not shown yet' } : dot))]
  })
  // What holds, comes before or is rested on stands left of what hangs on it.
  const lines = $derived.by((): Line[] => [
    ...shown.lines.map(({ name, from, to, ends, via }) => ({ from: to, to: from, back: true, name: via ? `${called(name)}, from ${via}` : called(name), dashed: !!via, ends: ends.toReversed().map((n) => (n ? String(n) : '?')) as [string, string] })),
    ...shown.rest.map(({ id, thing, name, out }) => (out ? { from: `more ${id}`, to: thing, name: called(name), back: true, dashed: true } : { from: thing, to: `more ${id}`, name: called(name), back: true, dashed: true })),
  ])
  const spell = (things: string[]) => things.map(encodeURIComponent).join('~')
  /** What stays opened without one: all that still hangs on the beginning. */
  function still(without: string) {
    const rest = opened.filter((thing) => thing !== without)
    const reached = reach(from, (thing) => (links.get(thing) ?? []).map((link) => other(link, thing)).filter((next) => rest.includes(next)))
    return rest.slice(1).filter((thing) => reached.has(thing))
  }
  function pick(id: string) {
    if (pinned) {
      if (!id) return
      return id.startsWith('more ') ? route.go(to('objects', Object.fromEntries(pinned))) : route.open(id, false)
    }
    if (!id) return route.back(0)
    if (id.startsWith('more ')) {
      const key = id.slice(5)
      const more = [...new Map(most).set(key, (most.get(key) ?? FIRST) + MORE)]
      return route.set({ more: more.map(([key, n]) => `${encodeURIComponent(key)}*${n}`).join('~') })
    }
    // A second click on the chosen one folds it away again, with what was opened only from there.
    if (id === route.last) return id === from ? route.back(0) : route.set({ open: spell(still(id)) }, true, [])
    route.open(id, false, { words: { open: spell(opened.includes(id) ? opened.slice(1) : [...opened.slice(1), id]) } })
  }
  // The legend: a kind or a link in it lists what one can begin from.
  const list = $derived(!pinned && isList(ask('list')) ? (ask('list') as keyof typeof lists) : null)
  const find = $derived(ask('find'))
  const own = $derived(list && startsOf(list))
  let told = $state.raw<{ of: string; all: Start[]; total: number } | null>(null)
  $effect(() => {
    if (!list || own) return
    void data.agents
    const [of, name, q] = [`${list} ${find}`, list, find]
    const stop = new AbortController()
    const timer = setTimeout(() => {
      const asked = name === 'call'
        ? get<{ calls: Call[]; total: number }>('calls', { q }, stop.signal).then(({ calls, total }) => ({ all: calls.map(ofCall), total }))
        : get<{ ended: Agent[]; total: number }>('agents', { q, most: { made: 'calls', started: 'started' }[name as string] ?? 'links', limit: MOST }, stop.signal).then(({ ended, total }) => ({ all: ended.map((agent) => ofAgent(agent, name)), total }))
      asked.then((found) => (told = { of, ...found }), (e) => stop.signal.aborted || (wrong = e.message))
    }, find ? 160 : 0)
    return () => (clearTimeout(timer), stop.abort())
  })
  const MOST = 80
  const starts = $derived.by(() => {
    if (!own) return told
    const words = find.toLowerCase().split(/\s+/).filter(Boolean)
    const all = own.filter((one) => words.every((word) => `${one.id} ${one.name}`.toLowerCase().includes(word)))
    return { of: '', all, total: all.length }
  })
  /** From a list of links one begins with those opened out. */
  function begin({ thing, n = 0 }: Start) {
    const more = lists[list!].open.map((link) => `${encodeURIComponent(`${thing} ${link}`)}*${Math.min(20, Math.max(FIRST, n))}`).join('~')
    return () => route.go(to('objects', { from: thing, more, list: list!, find }))
  }
  // The kind in the legend that is pointed at is lit in the picture.
  let pointed = $state('')
  const kindOf = (thing: string) => {
    const [kind, id] = split(thing)
    return kind === 'task' ? (data.byId.get(id)?.kind === 'epic' ? 'epic' : 'item') : kind
  }
  const lit = $derived.by(() => {
    const all = pointed ? shown.things.filter((thing) => kindOf(thing) === pointed) : []
    return all.length ? new Set(all) : null
  })

  const groups = $derived.by((): Group[] => {
    if (list) {
      const parts = (starts?.all ?? []).slice(0, MOST).map((one) => ({ key: one.thing, name: one.name, count: one.n, on: from === one.thing, pick: begin(one) }))
      return [{ name: lists[list].says, parts }]
    }
    const start = (thing: string) => () => route.go(to('objects', { from: thing }))
    const agents = data.live.filter((agent) => agent.state === 'running').slice(0, 6).map((agent) => ({ key: agent.id, name: titleOf(agent), state: agent.state, on: from === `agent:${agent.id}`, pick: start(`agent:${agent.id}`) }))
    return [{ name: 'Start from a project', parts: data.projects.map((name) => ({ key: name, name, on: from === `project:${name}`, pick: start(`project:${name}`) })) }, { name: 'Or from an active agent', parts: agents }]
  })
</script>

{#snippet facts()}
      <div class="facts bar">
        <p><b>{about(from).title}</b> <span class="quiet">and what hangs on it: {many(shown.things.length, 'object')}, {many(shown.lines.length, 'link')}</span></p>
        <Copy pin={'graph:' + to('objects', { from, open: ask('open'), more: ask('more'), hide: ask('hide') }).slice(2)} all={() => shown.things.map(lineOf)} n={shown.things.length} says="things around {split(from)[1]}" />
        <States of={kinds} />
        <span class="small quiet push">{phone.current ? 'A tap' : 'A click'} opens what hangs on a node, a second one folds it away. Dashed is what it has from the one above it.</span>
      </div>
{/snippet}

<div class="view">
  {#if !pinned}<Side name="Objects" {groups}>{#snippet first()}<h2 class="small quiet kinds">All kinds and their links</h2><Kinds on={list ?? ''} pick={(next) => route.set({ list: next === list ? '' : next, find: '' })} light={(kind) => (pointed = kind)} />
    {#if list}<input class="field find" placeholder={lists[list].filter} aria-label={lists[list].filter} value={find} oninput={(event) => route.set({ find: event.currentTarget.value }, false)} />{/if}{/snippet}
    {#if list && starts}<p class="small quiet rest">{!starts.all.length ? 'Nothing found.' : starts.total > Math.min(MOST, starts.all.length) ? `The first ${Math.min(MOST, starts.all.length)} of ${count(starts.total)}. Filter to find others.` : ''}</p>{/if}
    {#if phone.current && nodes.length}{@render facts()}{/if}
  </Side>{/if}
  <section class="card picture">
    {#if nodes.length}
      {#if !pinned && !phone.current}{@render facts()}{/if}
      <Graph by={[...drawn.opened, ask('more'), ask('hide')].join(' ')} {nodes} {lines} {lit} kind="layers" {picked} thingOf={(id) => (id.startsWith('more ') ? '' : id)} {lineOf} onpick={pick}
        near={phone.current ? (drawn.opened[0] ?? '') : null} under={sheet ? covered : 0} />
      {#if sheet}<Near id={split(sheet)[1].split(/[/#]/).at(-1)!.slice(0, 24)} title={about(sheet).title} state={about(sheet).state} go={pick} groups={joined} bind:height={covered} />{/if}
    {:else}
      <Nothing kind={wrong ? 'failed' : data.has.agents && data.has.tasks && !from ? 'empty' : 'loading'} says={wrong || (from ? 'Gathering its links' : 'There is nothing to start from yet: no project and no agent is known.')} />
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
    padding: 12px 20px;
    border-bottom: 1px solid var(--line);
  }
  b {
    font-weight: 500;
  }
  .kinds {
    padding: 6px 8px 0;
  }
  .find {
    width: 100%;
    margin-bottom: 8px;
    font-size: 12.5px;
  }
  .rest {
    padding: 8px 8px 0 20px;
  }
</style>
