<script lang="ts">
  import { untrack } from 'svelte'
  import { clock } from '../lib/clock.svelte.ts'
  import { data, get, titleOf, type Agent } from '../lib/data.svelte.ts'
  import { travel } from '../lib/move.ts'
  import { write } from '../lib/reference.ts'
  import { keep, keeps, route } from '../lib/route.svelte.ts'
  import { app, apps, when } from '../lib/words.ts'
  import { steady } from '../lib/steady.svelte.ts'
  import Fresh from '../parts/Fresh.svelte'
  import AgentRow from '../parts/AgentRow.svelte'
  import Again from '../parts/Again.svelte'
  import Choice from '../parts/Choice.svelte'
  import Copy from '../parts/Copy.svelte'
  import Icon from '../parts/Icon.svelte'
  import States from '../parts/States.svelte'
  import Times from '../parts/Times.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Side, { type Group, type Part } from '../parts/Side.svelte'

  let ended = $state.raw<Agent[]>([])
  let total = $state(0)
  let times = $state.raw<{ from: number; step: number; counts: [number, string, number][] } | null>(null)
  let projects = $state.raw<{ key: string; n: number }[]>([])
  /** The filter that the ended ones were asked for with. */
  let of = $state('')
  const filter = $derived({ q: route.ask('q'), app: route.ask('app'), account: route.ask('account'), project: route.ask('project'), since: route.ask('since'), until: route.ask('until') })
  const key = $derived(JSON.stringify(filter))
  $effect(() => {
    void data.ends
    const had = Math.max(untrack(() => ended.length), Number(untrack(() => route.sight('loaded')) ?? 0))
    const stop = new AbortController()
    get<{ ended: Agent[]; total: number; times: typeof times; projects: typeof projects }>('agents', { ...JSON.parse(key), limit: had > 100 ? had : '' }, stop.signal).then((found) => travel(() => ((ended = found.ended), (total = found.total), (of = key), (times = found.times), (projects = found.projects))), () => {})
    return () => stop.abort()
  })
  $effect(() => keeps('loaded', { save: () => ended.length, load: () => {} }))
  async function more() {
    const found = await get<{ ended: Agent[] }>('agents', { ...filter, offset: ended.length })
    const known = new Set(ended.map((agent) => agent.id))
    const more_ = found.ended.filter((agent) => !known.has(agent.id))
    ended = [...ended, ...more_]
    over.add(more_)
  }

  /** All that have ended and fit, however many. */
  async function everyone() {
    const all: Agent[] = []
    while (all.length < total) {
      const { ended } = await get<{ ended: Agent[] }>('agents', { ...filter, offset: all.length, limit: 2000 })
      if (!ended.length) break
      all.push(...ended)
    }
    return all
  }

  const hidden = $derived(route.hides())
  const words = $derived(filter.q.toLowerCase().split(/\s+/).filter(Boolean))
  const fits = (agent: Agent) =>
    (!filter.since || (agent.started ?? 0) >= Number(filter.since)) &&
    (!filter.until || (agent.started ?? 0) < Number(filter.until)) &&
    (!filter.app || agent.app === filter.app) &&
    (!filter.project || agent.project === filter.project) &&
    (!filter.account || agent.account === filter.account) &&
    words.every((word) => `${agent.id} ${agent.name} ${titleOf(agent)} ${agent.role} ${agent.model} ${agent.prompt}`.toLowerCase().includes(word))
  // Those that live, each below the one that started it. Who has ended is among them only when somebody below still lives.
  const tree = $derived.by(() => {
    const shown = data.live.filter((agent) => fits(agent) && !hidden.has(agent.state))
    const ids = new Set(shown.map((agent) => agent.id))
    const below = Map.groupBy(shown, (agent) => (agent.parent && ids.has(agent.parent) ? agent.parent : ''))
    const rows: { agent: Agent; depth: number }[] = []
    // Among those that one agent started, the longest silence comes first.
    const add = (id: string, depth: number) => {
      for (const agent of (below.get(id) ?? []).toSorted((a, b) => (a.updated ?? 0) - (b.updated ?? 0))) rows.push({ agent, depth }), add(agent.id, depth + 1)
    }
    add('', 0)
    return rows
  })
  const alive = steady(() => tree, ({ agent }) => agent.id, () => [key, route.ask('hide')])
  const over = steady(() => ended, (agent) => agent.id, () => of)
  const hold = (element: HTMLElement) => {
    const both = [alive.hold(element), over.hold(element)]
    return () => both.forEach((end) => end())
  }
  const states = $derived(Object.fromEntries([...Map.groupBy(data.live.filter(fits), (agent) => agent.state)].map(([state, all]) => [state, all.length])))
  const choose = (app = '', account = '') => route.set({ app, account })
  const groups = $derived.by((): Group[] => {
    const sum = (homes: typeof data.homes) => homes.reduce((sum, home) => sum + home.agents, 0)
    const parts: Part[] = [{ key: '', name: 'All homes', count: sum(data.homes), on: !filter.app, pick: () => choose() }]
    for (const [key, homes] of Map.groupBy(data.homes, (home) => home.app)) {
      parts.push({ key, name: app(key), mark: key, count: sum(homes), on: filter.app === key && !filter.account, pick: () => choose(key) })
      if (homes.length > 1)
        for (const home of homes) parts.push({ key: `${key}/${home.account}`, name: home.account, depth: 2, count: home.agents, on: filter.app === key && filter.account === home.account, pick: () => choose(key, home.account) })
    }
    return [{ name: 'Homes', parts }]
  })
  const filtered = $derived(!!(filter.q || filter.app || filter.project || filter.since))
</script>

<div class="view">
  <Side name="Agents" {groups}>
    {#each Object.keys(apps).filter((key) => data.state && !data.state.homes.some((home) => home.app === key)) as key (key)}
      <p class="small quiet gone">No home folder of {app(key)} was found on this machine.</p>
    {/each}
  </Side>
  <section class="card bench">
    <header class="bar">
      <Choice of={projects} />
      <States of={[...['running', 'idle', 'unknown'].filter((state) => state !== 'unknown' || states[state]).map((state) => ({ state, n: states[state] ?? 0 })), { state: 'ended', n: total }]} />
      {#if filter.since}<button class="pill tight on" onclick={() => route.set({ since: '', until: '' })}>began {when(Number(filter.since))} to {when(Number(filter.until))}<Icon name="close" size={12} /></button>{/if}
      <Again />
      <Copy all={async () => [...tree.map(({ agent }) => agent), ...(hidden.has('ended') ? [] : await everyone())].map(write.agent)} n={tree.length + (hidden.has('ended') ? 0 : total)} says="agents{filtered ? ' that match the filter' : ''}" />
      <input class="field push" placeholder="Filter agents by name, prompt, model or id" aria-label="Filter agents by name, prompt, model or id" value={route.ask('q')} oninput={(event) => route.set({ q: event.currentTarget.value }, false)} />
    </header>
    <Times bins={times} what="agent" now={clock.now} since={filter.since} until={filter.until} narrow={(since, until) => route.set({ since, until })} />
    <div class="scroll rows" {@attach keep('list')} {@attach hold}>
      <Fresh n={alive.fresh + over.fresh} take={() => (alive.take(), over.take())} />
      {#each alive.all as { agent, depth } (agent.id)}<AgentRow {agent} {depth} now={clock.now} />
      {:else}<div class="none"><Nothing kind={data.has.agents ? 'empty' : 'loading'} says={data.has.agents ? (hidden.has('running') ? 'Those that run are hidden.' : `No agent runs now${filtered ? ' that fits the filter' : ''}.`) : 'Looking who is at work'} /></div>{/each}
      {#if data.has.agents && !hidden.has('ended')}
        <h2 class="ended" data-move="ended">Ended</h2>
        {#each over.all as agent (agent.id)}<AgentRow {agent} now={clock.now} />{/each}
        {#if ended.length < total}<button class="pill more" onclick={more}>Show 100 more</button>{/if}
      {/if}
    </div>
  </section>
</div>

<style>
  .gone {
    padding: 16px 8px 0;
  }
  .none {
    height: 170px;
  }
  input {
    width: 310px;
  }
  .ended {
    margin: 20px 16px 6px;
  }
  .more {
    margin: 12px 12px;
  }
</style>
