<script lang="ts">
  import { filtered as pinList } from '../lib/boards.svelte.ts'
  import { untrack } from 'svelte'
  import { data, get, type Call } from '../lib/data.svelte.ts'
  import { spans, timed } from '../lib/filters.ts'
  import { travel } from '../lib/move.ts'
  import { write } from '../lib/reference.ts'
  import { keep, keeps, route } from '../lib/route.svelte.ts'
  import { app, count, many, when } from '../lib/words.ts'
  import Again from '../parts/Again.svelte'
  import Choice from '../parts/Choice.svelte'
  import Copy from '../parts/Copy.svelte'
  import { steady } from '../lib/steady.svelte.ts'
  import Fresh from '../parts/Fresh.svelte'
  import CallRow from '../parts/CallRow.svelte'
  import Icon from '../parts/Icon.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Times from '../parts/Times.svelte'
  import States from '../parts/States.svelte'
  import Side, { type Group, type Part } from '../parts/Side.svelte'

  type Page = {
    calls: Call[]
    more: boolean
    total: number
    facets: Record<string, [string | null, number][]>
    times: { from: number; step: number; counts: [number, string, number][] } | null
  }
  const filters = ['q', 'agent', 'app', 'account', 'model', 'tool', 'name', 'project', 'hide', 'since', 'until', 'last']
  const asked = $derived(Object.fromEntries(filters.map((name) => [name, route.ask(name)])))
  const key = $derived(JSON.stringify(asked))
  let calls = $state.raw<Call[]>([])
  let page = $state.raw<Page | null>(null)
  let more = false
  let busy = false
  let wrong = $state('')
  let list = $state<HTMLElement>()
  let shown = $state('')
  const now = $derived((void calls, Date.now()))
  /** What is asked for, with the time that a span up to now begins at. */
  const at = $derived(timed(asked, now))
  $effect(() => keeps('loaded', { save: () => calls.length, load: () => {} }))
  const rows = steady(() => calls, (call) => call.n, () => shown)

  $effect(() => {
    void data.calls
    const own = key
    const before = untrack(() => shown)
    const stop = new AbortController()
    // On the way back as many come at once as had been loaded.
    const had = before === own ? 0 : Number(untrack(() => route.sight('loaded')) ?? 0)
    const wanted = timed(JSON.parse(own))
    get<Page>('calls', { ...wanted, limit: had > 200 ? had : '' }, stop.signal).then(
      (found) =>
        travel(() => {
          // New calls come on top; what was loaded further down stays.
          const known = new Set(found.calls.map((call) => call.n))
          const older = before === own ? calls.filter((call) => !known.has(call.n) && call.at >= Number(wanted.since)) : []
          calls = [...found.calls, ...older]
          if (!older.length) more = found.more
          page = found
          wrong = ''
          shown = own
        }),
      (e) => stop.signal.aborted || (wrong = e.message),
    )
    return () => stop.abort()
  })
  async function next() {
    if (busy || !more) return
    busy = true
    const [own, last] = [key, calls.at(-1)!]
    const found = await get<Page>('calls', { ...at, at: last.at, n: last.n }).finally(() => (busy = false))
    if (own !== key) return
    calls = [...calls, ...found.calls]
    rows.add(found.calls)
    more = found.more
  }

  /** All that fit, however many. */
  async function everyCall() {
    const all: Call[] = []
    const wanted = timed(asked)
    for (let more = true; more; ) {
      const last = all.at(-1)
      const found = await get<Page>('calls', { ...wanted, limit: 2000, ...(last && { at: last.at, n: last.n }) })
      all.push(...found.calls)
      more = found.more
    }
    return all
  }

  const pickers: [string, string, (value: string) => string][] = [
    ['app', 'Any app', app], ['account', 'Any account', (v) => data.homes.filter(({ homes }) => homes.includes(v.split('|')[0])).map((home) => data.accountOf(home.app, home.account))[0] ?? v], ['model', 'Any model', (v) => v],
  ]
  const facet = (name: string) => page?.facets[name] ?? []
  /** What can be chosen for a filter. The folders of one account are one choice. */
  const choices = (name: string) => {
    if (name !== 'account') return facet(name)
    const sums = new Map<string | null, number>()
    for (const [value, n] of facet(name)) {
      const all = (value && data.homes.find(({ homes }) => homes.includes(value))?.homes.join('|')) || value
      sums.set(all, (sums.get(all) ?? 0) + n)
    }
    return [...sums]
  }
  const outcomes = $derived(
    ['answered', 'refused', 'notrun', 'untold', 'failed', 'unanswered']
      .map((state) => ({ state, n: facet('outcome').find(([value]) => value === state)?.[1] ?? 0 }))
      .filter(({ state, n }) => !['refused', 'notrun', 'untold'].includes(state) || n || route.hides().has(state)),
  )
  const groups = $derived.by((): Group[] => {
    const all = facet('tool').reduce((sum, [, n]) => sum + n, 0)
    const parts: Part[] = [{ key: '', name: 'All three tools', count: all, on: !asked.tool, pick: () => route.set({ tool: '', name: '' }) }]
    const asks = new Map(facet('tool'))
    for (const tool of [...new Set(['pensum', 'tabula', 'forma', ...asks.keys()])]) {
      parts.push({ key: tool!, name: tool!, count: page ? (asks.get(tool) ?? 0) : undefined, on: asked.tool === tool && !asked.name, pick: () => route.set({ tool: tool!, name: '' }) })
      if (asked.tool === tool)
        for (const [name, n] of facet('name')) parts.push({ key: `${tool}.${name}`, name: name!, depth: 2, count: n, on: asked.name === name, pick: () => route.set({ name: asked.name === name ? '' : name! }) })
    }
    const times = spans.map(([key, name]) => ({ key, name, on: asked.last === key, pick: () => route.set({ last: key, since: '', until: '' }) }))
    const ever = { key: 'all', name: 'All there is', on: !at.since && !at.until, pick: () => route.set({ last: '', since: '', until: '' }) }
    return [{ name: 'Asked', parts }, { name: 'Time', parts: [ever, ...times] }]
  })
  const by = $derived(asked.agent ? (data.names.get(asked.agent) ?? calls[0]?.by ?? asked.agent.slice(0, 8)) : '')

</script>

<div class="view">
  <Side name="History" {groups} />
  <section class="card bench">
    <header class="bar">
      <Choice of={facet('project').map(([key, n]) => ({ key: key ?? '?', n }))} />
      <span class="total">{page ? many(page.total, 'call') : ''}</span>
      <States of={outcomes} />
      {#each pickers as [name, any, say] (name)}
        <select class={['field small', { set: asked[name] }]} aria-label={any} value={asked[name]} onchange={(event) => route.set({ [name]: event.currentTarget.value })}>
          <option value="">{any}</option>
          {#if asked[name] && !choices(name).some(([value]) => (value ?? '?') === asked[name])}<option value={asked[name]}>{say(asked[name])}</option>{/if}
          {#each choices(name) as [value, n] (value)}<option value={value ?? '?'}>{value === null ? 'Unknown' : say(value)} ({count(n)})</option>{/each}
        </select>
      {/each}
      {#if at.since || at.until}
        <button class="pill tight on" onclick={() => route.set({ last: '', since: '', until: '' })}>{at.since ? when(Number(at.since)) : 'Start'} to {at.until ? when(Number(at.until)) : 'now'}<Icon name="close" size={12} /></button>
      {/if}
      {#if asked.agent}<button class="pill tight on" onclick={() => route.set({ agent: '' })}><span class="cut">By {by}</span><Icon name="close" size={12} /></button>{/if}
      <Again />
      <Copy pin={pinList('history')} all={async () => (await everyCall()).map(write.call)} n={page?.total ?? 0} says="calls{Object.values(asked).some(Boolean) ? ' that fit the filter' : ''}" />
      <input class="field push" placeholder="Filter calls by text" aria-label="Filter calls by text" value={route.ask('q')} oninput={(event) => route.set({ q: event.currentTarget.value }, false)} />
    </header>
    <Times bins={page?.times ?? null} what="call" {now} since={at.since} until={at.until} narrow={(since, until) => route.set({ last: '', since, until })} />
    <div class="scroll rows" bind:this={list} {@attach keep('list')} {@attach rows.hold} onscroll={() => list && list.scrollHeight - list.scrollTop - list.clientHeight < 1200 && next()}>
      <Fresh n={rows.fresh} take={rows.take} />
      {#each rows.all as call (call.n)}<CallRow {call} />
      {:else}
        {#if wrong}<Nothing kind="failed" says={wrong} />
        {:else if !page}<Nothing kind="loading" says="Looking up the calls" />
        {:else if Object.values(asked).some(Boolean)}
          <Nothing kind="empty" says="No call fits these filters."><button class="pill" onclick={() => route.set(Object.fromEntries(filters.map((name) => [name, ''])))}>Show all calls</button></Nothing>
        {:else}<Nothing kind="empty" says="No agent has called pensum, tabula or forma yet." />{/if}
      {/each}
    </div>
  </section>
</div>

<style>
  .total {
    min-width: 76px;
  }
  input {
    width: 210px;
  }
  select {
    height: 28px;
    max-width: 136px;
  }
  .set {
    border-color: var(--line-strong);
    background: var(--raised);
  }
  .pill .cut {
    max-width: 320px;
  }
</style>
