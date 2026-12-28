<script lang="ts">
  import { data, get, type Call } from '../lib/data.svelte.ts'
  import { route, to } from '../lib/route.svelte.ts'
  import { account, app, count, lasting, many, model, timeOf, when, whole } from '../lib/words.ts'
  import Chip from '../parts/Chip.svelte'
  import Icon from '../parts/Icon.svelte'
  import Rich from '../parts/Rich.svelte'

  type Page = {
    calls: Call[]
    more: boolean
    total?: number
    facets?: Record<string, [string | null, number][]>
    times?: { from: number; step: number; counts: [number, string, number][] } | null
  }
  const filters = ['q', 'agent', 'app', 'account', 'model', 'tool', 'name', 'project', 'outcome', 'since', 'until']
  const asked = $derived(Object.fromEntries(filters.map((name) => [name, route.ask(name)])))
  const key = $derived(JSON.stringify(asked))
  let q = $state(route.ask('q'))
  let calls = $state.raw<Call[]>([])
  let page = $state.raw<Page | null>(null)
  let more = $state(false)
  let busy = $state(false)
  let wrong = $state('')
  let list = $state<HTMLElement>()

  $effect(() => {
    void data.calls
    const words = JSON.parse(key)
    const stop = new AbortController()
    get<Page>('calls', words, stop.signal).then(
      (found) => {
        // New calls come on top; who has scrolled down keeps the place.
        const top = calls.length && list && list.scrollTop > 40 ? calls : null
        page = found
        wrong = ''
        if (top && shownKey === key) {
          const known = new Set(top.map((call) => call.n))
          calls = [...found.calls.filter((call) => !known.has(call.n) && call.at >= top[0].at), ...top]
        } else {
          calls = found.calls
          more = found.more
        }
        shownKey = key
      },
      (e) => stop.signal.aborted || (wrong = e.message),
    )
    return () => stop.abort()
  })
  let shownKey = ''
  async function next() {
    if (busy || !more) return
    busy = true
    const last = calls.at(-1)!
    const found = await get<Page>('calls', { ...asked, at: last.at, n: last.n }).finally(() => (busy = false))
    calls = [...calls, ...found.calls]
    more = found.more
  }
  const facets: [string, string, (value: string) => string][] = [
    ['tool', 'Any tool', (v) => v], ['name', 'Any call', (v) => v], ['app', 'Any app', app], ['account', 'Any account', (v) => v],
    ['model', 'Any model', (v) => v], ['project', 'Any project', (v) => v],
    ['outcome', 'Any outcome', (v) => ({ open: 'no answer', answered: 'answered', failed: 'failed' })[v] ?? v],
  ]
  const by = $derived(asked.agent ? (calls[0]?.by ?? asked.agent.slice(0, 8)) : '')
  const tints: Record<string, string> = { pensum: 'wool', tabula: 'wax', forma: 'verdigris' }

  let one = $state.raw<Call | null>(null)
  $effect(() => {
    const n = route.id
    if (!n) return void (one = null)
    get<Call>(`call/${n}`).then((found) => (one = found), (e) => (wrong = e.message))
  })
  const args = $derived.by(() => {
    if (!one) return ''
    try {
      return JSON.stringify(JSON.parse(one.args), null, 2)
    } catch {
      return one.args
    }
  })

  // The times can be narrowed by drawing over them.
  let width = $state(900)
  let drag = $state<[number, number] | null>(null)
  const bars = $derived.by(() => {
    const times = page?.times
    if (!times) return []
    const columns = new Map<number, { tool: string; n: number }[]>()
    for (const [column, tool, n] of times.counts) columns.set(column, [...(columns.get(column) ?? []), { tool, n }])
    const most = Math.max(...[...columns.values()].map((all) => all.reduce((sum, { n }) => sum + n, 0)))
    return [...columns].flatMap(([column, all]) => {
      let y = 46
      return all.sort((a, b) => a.tool.localeCompare(b.tool)).map(({ tool, n }) => {
        const h = Math.max(1.5, (n / most) * 42)
        return { key: `${column}${tool}`, x: (column / 121) * width, y: (y -= h), h, tool, n, at: times.from + column * times.step }
      })
    })
  })
  const timeAt = (x: number) => page!.times!.from + (x / width) * 121 * page!.times!.step
  function pull(event: PointerEvent) {
    const x = Math.max(0, Math.min(width, event.clientX - (event.currentTarget as Element).getBoundingClientRect().left))
    if (event.type === 'pointerdown') (event.currentTarget as Element).setPointerCapture(event.pointerId), (drag = [x, x])
    else if (drag && event.type === 'pointermove') drag = [drag[0], x]
    else if (drag) {
      const [a, b] = drag.toSorted((a, b) => a - b)
      if (b - a > 3) route.set({ since: String(Math.floor(timeAt(a))), until: String(Math.ceil(timeAt(b))) })
      drag = null
    }
  }
  const spans: [string, number][] = [['Last hour', 1], ['24 hours', 24], ['7 days', 168]]
  const open = (call: Call) => to('history', String(call.n), asked)
</script>

<div class="view" class:two={route.id}>
  <section class="card list">
    <header class="bar">
      <h1>History</h1>
      <span class="quiet">{page?.total === undefined ? '' : many(page.total, 'call')}</span>
      <input class="field push" placeholder="Words in what was asked or answered" aria-label="Words" bind:value={q} oninput={() => route.set({ q })} />
    </header>
    <div class="bar">
      {#each facets as [name, any, say] (name)}
        <select class="field small" class:set={asked[name]} aria-label={any} value={asked[name]} onchange={(event) => route.set({ [name]: event.currentTarget.value })}>
          <option value="">{any}</option>
          {#if asked[name] && !page?.facets?.[name]?.some(([value]) => (value ?? '?') === asked[name])}<option value={asked[name]}>{say(asked[name])}</option>{/if}
          {#each page?.facets?.[name] ?? [] as [value, n] (value)}<option value={value ?? '?'}>{value === null ? 'unknown' : say(value)} ({count(n)})</option>{/each}
        </select>
      {/each}
      {#each spans as [name, hours] (name)}<button class="pill tight" onclick={() => route.set({ since: String(Date.now() - hours * 3_600_000), until: '' })}>{name}</button>{/each}
      {#if asked.since || asked.until}
        <button class="pill tight on" onclick={() => route.set({ since: '', until: '' })}>
          {asked.since ? when(Number(asked.since)) : 'start'} to {asked.until ? when(Number(asked.until)) : 'now'}<Icon name="close" size={12} />
        </button>
      {/if}
      {#if asked.agent}<button class="pill tight on" onclick={() => route.set({ agent: '' })}>by {by}<Icon name="close" size={12} /></button>{/if}
    </div>
    <div class="times" bind:clientWidth={width}>
      <svg {width} height="48" role="img" aria-label="Calls over time. Draw over a part to see only that." onpointerdown={pull} onpointermove={pull} onpointerup={pull}>
        <path d="M0 47.500H{width}" stroke="var(--line)" />
        {#each bars as bar (bar.key)}<rect x={bar.x} y={bar.y} width={Math.max(1.5, width / 121 - 1.5)} height={bar.h} fill="var(--{tints[bar.tool]})"><title>{when(bar.at)}: {many(bar.n, 'call')} to {bar.tool}</title></rect>{/each}
        {#if asked.since && page?.times}<rect x={((Number(asked.since) - page.times.from) / page.times.step / 121) * width} width={Math.max(2, (((Number(asked.until) || Date.now()) - Number(asked.since)) / page.times.step / 121) * width)} height="48" class="chosen" />{/if}
        {#if drag}<rect x={Math.min(...drag)} width={Math.abs(drag[1] - drag[0])} height="48" class="chosen" />{/if}
      </svg>
    </div>
    {#if wrong}<p class="empty">{wrong}</p>{/if}
    <div class="scroll rows" bind:this={list} onscroll={() => list && list.scrollHeight - list.scrollTop - list.clientHeight < 900 && next()}>
      {#each calls as call (call.n)}
        <a class="row" href={open(call)} aria-current={String(call.n) === route.id || undefined} data-row style:--c="var(--{tints[call.tool]})">
          <time class="small quiet" title={whole(call.at)}>{when(call.at)}</time>
          <span class="tool">{call.tool}<b>{call.name}</b></span>
          <span class="cut code">{call.args.replace(/\s+/g, ' ')}</span>
          {#if call.outcome !== 'answered'}<Chip state={call.outcome === 'open' ? 'unanswered' : call.outcome} />{/if}
          <span class="cut by">{call.by ?? call.agent.slice(0, 8)}<span class="quiet">{call.model ?? app(call.app)}</span></span>
          <span class="small quiet took">{lasting(call.took)}</span>
        </a>
      {:else}
        {#if page && !wrong}<p class="empty">{Object.values(asked).some(Boolean) ? 'No call fits these filters.' : 'No agent has called pensum, tabula or forma yet.'}</p>{/if}
      {/each}
      {#if more}<p class="empty quiet">Older ones follow</p>{/if}
    </div>
  </section>
  {#if one && route.id}
    <article class="card scroll one">
      <header>
        <Chip state={one.outcome === 'open' ? 'unanswered' : one.outcome} />
        <a class="pill tight" href={to('objects', `call:${one.n}`)}><Icon name="objects" size={14} />As object</a>
        <a class="push" href={to('history', '', asked)} aria-label="Close"><Icon name="close" /></a>
      </header>
      <h1>{one.tool} {one.name}</h1>
      <p class="quiet small">{whole(one.at)}{one.took !== null ? `, answered after ${lasting(one.took)}` : ''}</p>
      <p class="small">by <a class="who" href={to('agents', one.agent)}>{one.by ?? one.agent}</a>, {model(one.model)}, {account(one.app, one.account)}{one.project ? `, in ${one.project}` : ''}</p>
      <h2>Asked</h2>
      <p class="text code"><Rich text={args} /></p>
      <h2>Answered</h2>
      <p class="text code"><Rich text={one.answer ?? (one.outcome === 'open' ? `No answer is recorded. It was asked at ${timeOf(one.at)}.` : 'The answer was empty.')} /></p>
    </article>
  {/if}
</div>

<style>
  .two {
    grid-template-columns: minmax(0, 1fr) minmax(380px, 38vw);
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
  header input {
    width: 300px;
  }
  select {
    height: 28px;
    max-width: 170px;
  }
  .set {
    border-color: var(--wool);
  }
  .times {
    margin: 12px 0 8px;
  }
  svg {
    display: block;
    cursor: crosshair;
    touch-action: none;
  }
  .chosen {
    fill: var(--ink);
    opacity: 0.13;
    pointer-events: none;
  }
  .rows {
    padding: 0 0 12px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 14px;
    height: 34px;
    padding: 0 12px;
    border-radius: 9px;
    content-visibility: auto;
    contain-intrinsic-height: 34px;
  }
  .row:hover {
    background: var(--raised);
  }
  .row[aria-current] {
    background: color-mix(in srgb, var(--wool) 22%, transparent);
  }
  time {
    flex: 0 0 92px;
    font-variant-numeric: tabular-nums;
  }
  .tool {
    flex: 0 0 142px;
    color: color-mix(in srgb, var(--c) 78%, var(--ink));
  }
  .tool b {
    margin-left: 6px;
    font-weight: 500;
    color: var(--ink);
  }
  .row .code {
    flex: 1;
    color: var(--ink-2);
  }
  .by {
    flex: 0 1 270px;
    text-align: right;
  }
  .by span {
    margin-left: 8px;
  }
  .took {
    flex: 0 0 52px;
    text-align: right;
  }
  .one {
    padding: 16px 20px 26px;
  }
  .one h1 {
    font-size: 23px;
  }
  .one h2 {
    margin: 18px 0 6px;
    color: var(--ink-3);
  }
  .who {
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
    text-underline-offset: 3px;
  }
  .text {
    padding: 12px 14px;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--well);
    line-height: 1.55;
  }
</style>
