<script lang="ts">
  import { data, get, holderOf, type Agent } from '../lib/data.svelte.ts'
  import { route, to } from '../lib/route.svelte.ts'
  import { account, app, apps, count, lasting, many, model, whole } from '../lib/words.ts'
  import AgentRow from '../parts/AgentRow.svelte'
  import Chip from '../parts/Chip.svelte'
  import Icon from '../parts/Icon.svelte'
  import Rich from '../parts/Rich.svelte'
  import TaskRow from '../parts/TaskRow.svelte'

  type One = { agent: Agent; parent: Agent | null; children: Agent[]; file: string | null }
  let now = $state(Date.now())
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 10_000)
    return () => clearInterval(timer)
  })

  let ended = $state.raw<Agent[]>([])
  let total = $state(0)
  let q = $state(route.ask('q'))
  const filter = $derived({ q: route.ask('q'), app: route.ask('app'), account: route.ask('account') })
  $effect(() => {
    void data.agents
    const stop = new AbortController()
    get<{ ended: Agent[]; total: number }>('agents', filter, stop.signal).then((found) => ((ended = found.ended), (total = found.total)), () => {})
    return () => stop.abort()
  })
  async function more() {
    const found = await get<{ ended: Agent[] }>('agents', { ...filter, offset: ended.length })
    const known = new Set(ended.map((agent) => agent.id))
    ended = [...ended, ...found.ended.filter((agent) => !known.has(agent.id))]
  }

  const words = $derived(filter.q.toLowerCase().split(/\s+/).filter(Boolean))
  const fits = (agent: Agent) =>
    (!filter.app || agent.app === filter.app) &&
    (!filter.account || agent.account === filter.account) &&
    words.every((word) => `${agent.id} ${agent.name} ${agent.role} ${agent.model} ${agent.prompt}`.toLowerCase().includes(word))
  // Those that live, each below the one that started it. Who has ended is among them only when somebody below still lives.
  const tree = $derived.by(() => {
    const shown = data.live.filter(fits)
    const ids = new Set(shown.map((agent) => agent.id))
    const below = Map.groupBy(shown, (agent) => (agent.parent && ids.has(agent.parent) ? agent.parent : ''))
    const rows: { agent: Agent; depth: number }[] = []
    const add = (id: string, depth: number) => {
      for (const agent of below.get(id) ?? []) rows.push({ agent, depth }), add(agent.id, depth + 1)
    }
    add('', 0)
    return rows
  })
  const states = $derived(Object.entries(Object.groupBy(data.live, (agent) => agent.state)))

  let one = $state.raw<One | null>(null)
  let wrong = $state('')
  $effect(() => {
    const id = route.id
    void data.agents
    if (!id) return void ((one = null), (wrong = ''))
    const stop = new AbortController()
    get<One>('agent', { id }, stop.signal).then(
      (found) => ((one = found), (wrong = '')),
      (e) => stop.signal.aborted || ((one = null), (wrong = e.message)),
    )
    return () => stop.abort()
  })
  const has = $derived(one ? data.tasks.filter((item) => item.state === 'claimed' && holderOf(item) === one!.agent.id) : [])
  const choose = (home: { app: string; account: string } | null) => route.set({ app: home?.app ?? '', account: home?.account ?? '' })
</script>

<div class="view" class:two={route.id}>
  <section class="card list">
    <header class="bar">
      <h1>Agents</h1>
      {#each states as [state, all] (state)}{#if state !== 'ended'}<Chip {state} /><span class="n">{count(all?.length ?? 0)}</span>{/if}{/each}
      <input class="field push" placeholder="Name, prompt, model or id" aria-label="Filter agents" bind:value={q} oninput={() => route.set({ q })} />
    </header>
    <div class="bar homes">
      <button class="pill tight" aria-pressed={!filter.app} onclick={() => choose(null)}>All homes</button>
      {#each data.homes as home (home.app + home.account)}
        <button class="pill tight" aria-pressed={filter.app === home.app && filter.account === home.account} onclick={() => choose(home)}>
          {account(home.app, home.account)}<span>{count(home.agents)}</span>
        </button>
      {/each}
      {#each Object.keys(apps).filter((key) => data.state && !data.state.homes.some((home) => home.app === key)) as key (key)}
        <span class="small quiet">No home folder of {app(key)} was found.</span>
      {/each}
    </div>
    <div class="scroll rows">
      {#each tree as { agent, depth } (agent.id)}<AgentRow {agent} {depth} {now} on={agent.id === route.id} />{:else}<p class="empty">No agent runs{filter.q || filter.app ? ' that fits the filter' : ''}.</p>{/each}
      <h2 class="ended">Ended <span class="quiet">{count(total)}</span></h2>
      {#each ended as agent (agent.id)}<AgentRow {agent} {now} on={agent.id === route.id} />{/each}
      {#if ended.length < total}<button class="pill more" onclick={more}>Show 100 more</button>{/if}
    </div>
  </section>
  {#if route.id}
    <article class="card scroll one">
      {#if one}
        {@const agent = one.agent}
        <header>
          <Chip state={agent.state} /><span class="small quiet">{agent.why}</span>
          <a class="push" href={to('agents', '', filter)} aria-label="Close"><Icon name="close" /></a>
        </header>
        <h1>{agent.name ?? agent.role ?? 'Without a name'}</h1>
        <div class="bar links">
          <a class="pill tight" href={to('history', '', { agent: agent.id })}>{many(agent.calls, 'call')} to the tools</a>
          <a class="pill tight" href={to('objects', `agent:${agent.id}`)}><Icon name="objects" size={14} />As object</a>
        </div>
        <dl>
          <dt>App</dt><dd>{account(agent.app, agent.account)}</dd>
          <dt>Model</dt><dd>{model(agent.model)}</dd>
          {#if agent.role}<dt>Kind</dt><dd>{agent.role}</dd>{/if}
          <dt>Project</dt><dd>{agent.project ?? 'unknown'}</dd>
          <dt>Folder</dt><dd class="code">{agent.cwd ?? 'unknown'}</dd>
          <dt>Began</dt><dd>{agent.started ? whole(agent.started) : 'unknown'}</dd>
          <dt>Last wrote</dt><dd>{agent.updated ? whole(agent.updated) : 'unknown'}{agent.started && agent.updated ? `, ${lasting(agent.updated - agent.started)} after it began` : ''}</dd>
          <dt>Id</dt><dd class="code">{agent.id}</dd>
        </dl>
        {#if one.parent}<h2>Started by</h2><a class="sub" href={to('agents', one.parent.id)}><Chip state={one.parent.state} /><span class="cut">{one.parent.name ?? one.parent.id}</span></a>{/if}
        {#if has.length}<h2>Has claimed</h2>{#each has as item (item.id)}<TaskRow {item} href={to('tasks', item.id, { project: item.project })} />{/each}{/if}
        {#if agent.latest && agent.latest !== agent.prompt}<h2>Asked last</h2><p class="prompt"><Rich text={agent.latest} /></p>{/if}
        <h2>Its prompt</h2>
        <p class="prompt"><Rich text={agent.prompt ?? 'None was recorded.'} /></p>
        {#if one.children.length}
          <h2>Started {many(one.children.length, 'agent')}</h2>
          {#each one.children as child (child.id)}
            <a class="sub" href={to('agents', child.id)}><Chip state={child.state} /><span class="cut">{child.name ?? child.role ?? child.id}</span><span class="small quiet push">{model(child.model)}</span></a>
          {/each}
        {/if}
      {:else}
        <p class="empty">{wrong || 'Looking it up'}</p>
      {/if}
    </article>
  {/if}
</div>

<style>
  .two {
    grid-template-columns: minmax(0, 1fr) minmax(360px, 31vw);
  }
  .list {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: 16px 10px 0;
  }
  .list > * {
    padding-inline: 10px;
  }
  .n {
    margin-right: 8px;
    font-variant-numeric: tabular-nums;
  }
  header input {
    width: 250px;
  }
  .homes {
    margin-bottom: 10px;
  }
  .homes span {
    opacity: 0.7;
  }
  .rows {
    padding: 0 0 14px;
  }
  .ended {
    margin: 18px 12px 6px;
  }
  .more {
    margin: 10px 12px;
  }
  .one {
    padding: 16px 20px 26px;
  }
  .one h1 {
    font-size: 22px;
    margin-bottom: 10px;
    overflow-wrap: anywhere;
  }
  .one h2 {
    margin: 20px 0 6px;
    color: var(--ink-3);
  }
  dl {
    display: grid;
    grid-template-columns: 88px minmax(0, 1fr);
    gap: 5px 12px;
    margin: 16px 0 0;
  }
  dt {
    color: var(--ink-3);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .prompt {
    padding: 12px 14px;
    border-radius: 14px;
    background: var(--well);
    border: 1px solid var(--line);
    max-height: 340px;
    overflow: auto;
  }
  .sub {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 32px;
  }
  .sub:hover .cut {
    text-decoration: underline;
  }
</style>
