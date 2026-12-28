<script lang="ts">
  import { untrack } from 'svelte'
  import { data, get, type Call } from '../lib/data.svelte.ts'
  import { cooled } from '../lib/heat.ts'
  import { travel } from '../lib/move.ts'
  import { write } from '../lib/reference.ts'
  import { keep, route } from '../lib/route.svelte.ts'
  import { app, count, many, when } from '../lib/words.ts'
  import Copy from '../parts/Copy.svelte'
  import { steady } from '../lib/steady.svelte.ts'
  import Fresh from '../parts/Fresh.svelte'
  import CallRow from '../parts/CallRow.svelte'
  import Icon from '../parts/Icon.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Side, { type Group, type Part } from '../parts/Side.svelte'

  type Page = {
    calls: Call[]
    more: boolean
    total: number
    facets: Record<string, [string | null, number][]>
    times: { from: number; step: number; counts: [number, string, number][] } | null
  }
  const filters = ['q', 'agent', 'app', 'account', 'model', 'tool', 'name', 'project', 'outcome', 'since', 'until']
  const asked = $derived(Object.fromEntries(filters.map((name) => [name, route.ask(name)])))
  const key = $derived(JSON.stringify(asked))
  let q = $state(route.ask('q'))
  let calls = $state.raw<Call[]>([])
  let page = $state.raw<Page | null>(null)
  let more = false
  let busy = false
  let wrong = $state('')
  let list = $state<HTMLElement>()
  let shown = $state('')
  const rows = steady(() => calls, (call) => call.n, () => shown)

  $effect(() => {
    void data.calls
    const own = key
    const before = untrack(() => shown)
    const stop = new AbortController()
    get<Page>('calls', JSON.parse(own), stop.signal).then(
      (found) =>
        travel(() => {
          // New calls come on top; what was loaded further down stays.
          const known = new Set(found.calls.map((call) => call.n))
          const older = before === own ? calls.filter((call) => !known.has(call.n)) : []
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
    const found = await get<Page>('calls', { ...asked, at: last.at, n: last.n }).finally(() => (busy = false))
    if (own !== key) return
    calls = [...calls, ...found.calls]
    rows.add(found.calls)
    more = found.more
  }

  /** All that fit, however many. */
  async function everyCall() {
    const all: Call[] = []
    for (let more = true; more; ) {
      const last = all.at(-1)
      const found = await get<Page>('calls', { ...asked, limit: 2000, ...(last && { at: last.at, n: last.n }) })
      all.push(...found.calls)
      more = found.more
    }
    return all
  }

  const say = (outcome: string) => (outcome === 'open' ? 'no answer' : outcome)
  const pickers: [string, string, (value: string) => string][] = [
    ['app', 'Any app', app], ['account', 'Any account', (v) => v], ['model', 'Any model', (v) => v], ['project', 'Any project', (v) => v],
  ]
  const spans: [string, number][] = [['Last hour', 1], ['24 hours', 24], ['7 days', 168]]
  const facet = (name: string) => page?.facets[name] ?? []
  const groups = $derived.by((): Group[] => {
    const all = facet('tool').reduce((sum, [, n]) => sum + n, 0)
    const parts: Part[] = [{ key: '', name: 'All three tools', count: all, on: !asked.tool, pick: () => route.set({ tool: '', name: '' }) }]
    for (const [tool, n] of facet('tool')) {
      parts.push({ key: tool!, name: tool!, count: n, on: asked.tool === tool && !asked.name, pick: () => route.set({ tool: tool!, name: '' }) })
      if (asked.tool === tool)
        for (const [name, n] of facet('name')) parts.push({ key: `${tool}.${name}`, name: name!, depth: 2, count: n, on: asked.name === name, pick: () => route.set({ name: asked.name === name ? '' : name! }) })
    }
    const states: Record<string, string> = { open: 'unanswered', answered: 'answered', failed: 'failed' }
    const outcomes = facet('outcome').map(([value, n]) => ({ key: value!, name: say(value!), state: states[value!], count: n, on: asked.outcome === value, pick: () => route.set({ outcome: asked.outcome === value ? '' : value! }) }))
    const times = spans.map(([name, hours]) => ({ key: name, name, pick: () => route.set({ since: String(Date.now() - hours * 3_600_000), until: '' }) }))
    const ever = { key: 'all', name: 'All there is', on: !asked.since && !asked.until, pick: () => route.set({ since: '', until: '' }) }
    return [{ name: 'Asked', parts }, { name: 'Outcome', parts: outcomes }, { name: 'Time', parts: [ever, ...times] }]
  })
  const by = $derived(asked.agent ? (data.names.get(asked.agent) ?? calls[0]?.by ?? asked.agent.slice(0, 8)) : '')

  const now = $derived((void calls, Date.now()))
  // The times can be narrowed by drawing over them.
  const STEPS = 121
  let width = $state(900)
  let drag = $state<[number, number] | null>(null)
  const bars = $derived.by(() => {
    if (!page?.times) return []
    const { from, step, counts } = page.times
    const sums = new Map<number, number>()
    for (const [column, , n] of counts) sums.set(column, (sums.get(column) ?? 0) + n)
    const most = Math.max(...sums.values())
    return [...sums].map(([column, n]) => ({ column, n, h: Math.max(2, (n / most) * 42), at: from + column * step }))
  })
  const placeOf = (at: number) => ((at - page!.times!.from) / page!.times!.step / STEPS) * width
  const timeAt = (x: number) => page!.times!.from + (x / width) * STEPS * page!.times!.step
  function pull(event: PointerEvent) {
    const strip = event.currentTarget as Element
    const x = Math.max(0, Math.min(width, event.clientX - strip.getBoundingClientRect().left))
    if (event.type === 'pointerdown') strip.setPointerCapture(event.pointerId), (drag = [x, x])
    else if (drag && event.type === 'pointermove') drag = [drag[0], x]
    else if (drag) {
      const [a, b] = drag.toSorted((a, b) => a - b)
      if (b - a > 3 && page?.times) route.set({ since: String(Math.floor(timeAt(a))), until: String(Math.ceil(timeAt(b))) })
      drag = null
    }
  }
  const chosen = $derived.by(() => {
    if (drag) return { x: Math.min(...drag), w: Math.abs(drag[1] - drag[0]) }
    if (!asked.since || !page?.times) return null
    const x = Math.max(0, placeOf(Number(asked.since)))
    return { x, w: Math.max(2, placeOf(Number(asked.until) || now) - x) }
  })
</script>

<div class="view">
  <Side name="History" {groups} />
  <section class="card bench">
    <header class="bar">
      <span class="total">{page ? many(page.total, 'call') : ''}</span>
      <Copy all={async () => (await everyCall()).map(write.call)} n={page?.total ?? 0} says="calls{Object.values(asked).some(Boolean) ? ' that fit the filter' : ''}" />
      {#each pickers as [name, any, say] (name)}
        <select class={['field small', { set: asked[name] }]} aria-label={any} value={asked[name]} onchange={(event) => route.set({ [name]: event.currentTarget.value })}>
          <option value="">{any}</option>
          {#if asked[name] && !facet(name).some(([value]) => (value ?? '?') === asked[name])}<option value={asked[name]}>{say(asked[name])}</option>{/if}
          {#each facet(name) as [value, n] (value)}<option value={value ?? '?'}>{value === null ? 'unknown' : say(value)} ({count(n)})</option>{/each}
        </select>
      {/each}
      {#if asked.since || asked.until}
        <button class="pill tight on" onclick={() => route.set({ since: '', until: '' })}>{asked.since ? when(Number(asked.since)) : 'start'} to {asked.until ? when(Number(asked.until)) : 'now'}<Icon name="close" size={12} /></button>
      {/if}
      {#if asked.agent}<button class="pill tight on" onclick={() => route.set({ agent: '' })}><span class="cut">by {by}</span><Icon name="close" size={12} /></button>{/if}
      <input class="field push" placeholder="Words asked or answered" aria-label="Words" bind:value={q} oninput={() => route.set({ q })} />
    </header>
    <div class="times" bind:clientWidth={width}>
      <svg {width} height="48" role="img" aria-label="Calls over time. Draw over a part to see only that." onpointerdown={pull} onpointermove={pull} onpointerup={pull}>
        <path d="M0 47.500H{width}" stroke="var(--line)" />
        {#each bars as bar (bar.column)}
          <rect x={(bar.column / STEPS) * width} y={47 - bar.h} width={Math.max(1.5, width / STEPS - 1.5)} height={bar.h} rx="1.500" fill="var(--{cooled(now - bar.at)})"><title>{when(bar.at)}: {many(bar.n, 'call')}</title></rect>
        {/each}
        {#if chosen}<rect x={chosen.x} width={chosen.w} height="48" class="span" />{/if}
      </svg>
    </div>
    <div class="scroll rows" bind:this={list} {@attach keep('list')} {@attach rows.hold} onscroll={() => list && list.scrollHeight - list.scrollTop - list.clientHeight < 1200 && next()}>
      <Fresh n={rows.fresh} take={rows.take} />
      {#each rows.all as call (call.n)}<CallRow {call} />
      {:else}
        {#if wrong}<Nothing kind="failed" says={wrong} />
        {:else if !page}<Nothing kind="loading" says="Looking up the calls" />
        {:else if Object.values(asked).some(Boolean)}
          <Nothing kind="empty" says="No call fits these filters."><button class="pill" onclick={() => ((q = ''), route.set(Object.fromEntries(filters.map((name) => [name, '']))))}>Show all calls</button></Nothing>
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
    max-width: 150px;
  }
  .set {
    border-color: var(--line-strong);
    background: var(--raised);
  }
  .pill .cut {
    max-width: 160px;
  }
  .times {
    flex: none;
    height: 48px;
    margin: 0 8px 8px;
  }
  svg {
    display: block;
    cursor: crosshair;
    touch-action: none;
  }
  .span {
    fill: var(--ink);
    opacity: 0.12;
    pointer-events: none;
  }
</style>
