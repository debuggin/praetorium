<script lang="ts">
  import { boards, followBoards, outlined } from './lib/boards.svelte.ts'
  import Arrange from './parts/Arrange.svelte'
  import PinTo from './parts/PinTo.svelte'
  import Boards from './parts/Boards.svelte'
  import { alone as single, titles } from './lib/grid.ts'
  import { data } from './lib/data.svelte.ts'
  import { onTop } from './lib/layers.svelte.ts'
  import { follow, intoView, ownWindow, route, to } from './lib/route.svelte.ts'
  import { copied, copy, heldBy, here, picks, together } from './lib/picks.svelte.ts'
  import { groupOf } from './lib/named.svelte.ts'
  import { down, isSelecting, letGo, press, release } from './lib/select.ts'
  import { count, timeOf } from './lib/words.ts'
  import { phone } from './lib/phone.ts'
  import Bar from './parts/Bar.svelte'
  import Copy from './parts/Copy.svelte'
  import Drawer from './parts/Drawer.svelte'
  import Glyph from './parts/Glyph.svelte'
  import Icon from './parts/Icon.svelte'
  import Leave from './parts/Leave.svelte'
  import Light from './parts/Light.svelte'
  import Loom from './parts/Loom.svelte'
  import Mark from './parts/Mark.svelte'
  import Network from './parts/Network.svelte'
  import Panel from './parts/Panel.svelte'
  import Path from './parts/Path.svelte'
  import Search from './parts/Search.svelte'
  import Tip from './parts/Tip.svelte'
  import { besides, side, turn, turns } from './parts/Side.svelte'
  import Agents from './views/Agents.svelte'
  import Board from './views/Board.svelte'
  import Code from './views/Code.svelte'
  import Graph from './views/Graph.svelte'
  import History from './views/History.svelte'
  import Memories from './views/Memories.svelte'
  import Objects from './views/Objects.svelte'
  import Progress from './views/Progress.svelte'
  import Start from './views/Start.svelte'
  import Tasks from './views/Tasks.svelte'
  import Usage from './views/Usage.svelte'

  const views = [
    { key: 'start', name: 'Start', view: Start },
    { key: 'agents', name: 'Agents', view: Agents },
    { key: 'history', name: 'History', view: History },
    { key: 'tasks', name: 'Tasks', view: Tasks },
    { key: 'graph', name: 'Graph', view: Graph },
    { key: 'progress', name: 'Progress', view: Progress },
    { key: 'objects', name: 'Objects', view: Objects },
    { key: 'memories', name: 'Memories', view: Memories },
    { key: 'code', name: 'Code', view: Code },
    { key: 'usage', name: 'Usage', view: Usage },
    { key: 'board', name: 'Boards', view: Board },
  ]
  const board = $derived(route.view === 'board' || !!boards.id || boards.bare)
  const now = $derived(board ? { key: route.view, name: boards.alone ? titles[boards.alone] : (boards.current?.name ?? 'Boards'), view: Board } : views.find((view) => view.key === route.view) ?? views[0])
  /** The cards alone: in a widget, and in a window of the board's own, where the bar comes from the upper edge. */
  const alone = $derived(boards.bare || (board && ownWindow && (!boards.draft || outlined)))
  /** Praetorium's own window for a board has no frame, and gives the page this to close it. */
  const close = (window as { praetoriumClose?: () => void }).praetoriumClose
  /** What was opened from such a board takes its place, without the menu. The way back to it stands above. */
  const over = $derived(board ? '' : route.board)
  const from = $derived(over.startsWith('card/') ? titles[single[over.slice(5)]] : (boards.all.find(({ id }) => id === over.split('/')[1])?.name ?? 'the board'))
  let searching = $state(false)
  onTop('search', () => searching, { show: () => (searching = true), hide: () => (searching = false) })
  onTop('pin', () => !!boards.pin, { hide: () => (boards.pin = '') })
  data.follow()
  followBoards()

  const running = $derived(data.live.filter((agent) => agent.state === 'running').length)
  const reading = $derived(data.state?.reading)
  const whole = $derived(route.ask('whole') === 'yes' && route.way.length > 0)

  /** In a graph on a phone the chosen thing stands below it (parts/Near), until one opens it. */
  const below = $derived(phone.current && ['graph', 'objects'].includes(now.key) && !whole)

  const lines = () => picks.all.map((pick) => pick.line())

  /** The next or the one before in the list that the chosen thing stands in. */
  function step(by: number) {
    const rows = [...document.querySelectorAll<HTMLAnchorElement>('.view .bench a.row[data-in]')]
    const at = rows.findIndex((row) => row.dataset.in === route.way[0])
    const row = rows[at < 0 ? 0 : Math.max(0, Math.min(rows.length - 1, at + by))]
    row?.click()
    row?.scrollIntoView({ block: 'nearest' })
  }
  /** Where the keyboard is, is shown from the first key that moves it until the pointer is used again. */
  const byHand = () => delete document.documentElement.dataset.keys
  function byKeys({ key, target }: KeyboardEvent) {
    const typing = target instanceof HTMLElement && target.matches('input, textarea')
    if (key === 'Tab' || (!typing && (key === 'Enter' || key === 'Escape' || key === ' ' || key.startsWith('Arrow')))) document.documentElement.dataset.keys = ''
  }
  function key(event: KeyboardEvent) {
    if (document.querySelector('dialog[open]') && !searching) return
    if (boards.draft) {
      if (event.key === 'Escape' && (outlined || route.top === 'arrange') && !boards.saving) {
        // The same key would close at once what asks.
        event.preventDefault()
        if (!boards.letGo()) boards.leave()
      }
      return
    }
    const typing = event.target instanceof HTMLElement && event.target.matches('input, select, textarea')
    const plain = !event.ctrlKey && !event.metaKey && !event.altKey
    if ((event.key === 'k' && (event.ctrlKey || event.metaKey)) || (event.key === '/' && !typing)) {
      event.preventDefault()
      searching = true
    } else if (event.key === 'Escape') {
      // It closes only what lies on top, and that closes by itself.
      if (route.top) return
      if (typing) (event.target as HTMLElement).blur()
      else if (picks.all.length) picks.clear()
      else route.back(route.way.length - 1)
    } else if (!typing && plain && event.key === 'c' && !isSelecting()) {
      const own = heldBy(document.activeElement)?.line ?? here.line
      if (picks.all.length) copy(together(lines()))
      else if (own) copy(own())
    } else if (!typing && plain && views['1234567890'.indexOf(event.key)]) route.visit(views['1234567890'.indexOf(event.key)].key)
    else if (!typing && plain && (event.key === 'j' || event.key === 'k')) step(event.key === 'j' ? 1 : -1)
  }
</script>

<svelte:window onkeydown={key} onclick={follow} onkeydowncapture={byKeys} onpointerdowncapture={(event) => (byHand(), press(event))} onpointerupcapture={release} onpointercancelcapture={release} onmousedowncapture={down} onclickcapture={letGo} />

{#snippet home()}
  <a class="pill home" href={to(over)} onclick={(event) => { event.preventDefault(); route.toBoard() }}><Icon name="back" size={16} /><span class="cut">Back to {from}</span></a>
{/snippet}

{#snippet parts()}<button class="tool" popovertarget="side" aria-label="Parts of {now.name}"><Icon name="side" size={20} /></button>{/snippet}

{#snippet top()}
  <div class="line" inert={outlined}>
    {#if !phone.current}<a class="way" {...intoView('start')} aria-label="Start"><Mark name="praetorium" size={26} /></a>{/if}
    <Path view={now.name} />
    {#if !phone.current && !alone}{@render note()}{/if}
    <span class="push"></span>
    {#if boards.current && !route.way.length}<Arrange />{/if}
    {#if !boards.draft || outlined}<Boards />{#if !phone.current}<Light />{/if}{/if}
    {#if alone && close}<button class="pill" onclick={() => close()}>Close</button>{/if}
  </div>
{/snippet}

{#snippet note()}
  {#if boards.pinned}
    <p class="note" role="status"><Icon name="pin" /><span class="cut">Pinned to {boards.pinned}</span></p>
  {:else if copied.text || copied.wrong}
    <p class="note" role="status"><Glyph state={copied.wrong ? 'failed' : 'claimed'} /><span class="cut">{copied.wrong || `Copied: ${copied.text}`}</span></p>
  {:else if picks.all.length}
    <p class="note">{picks.all.length} chosen<Copy all={lines} n={picks.all.length} />
      <button class="pill tight" onclick={() => (route.open(groupOf(picks.all.map((pick) => pick.thing)), null, false), picks.clear())}>Open together</button>
      <button class="pill tight" onclick={() => picks.clear()}>Let go</button></p>
  {:else if data.gone}
    <p class="note"><Glyph state="failed" />Not live since {timeOf(data.gone)}: praetorium has stopped. What you see is as it was.</p>
  {:else if reading?.first}
    <p class="note" role="status">
      <Glyph state="running" />Reading records for the first time can take a few minutes.
      {#if reading.total}<span>{count(reading.done)} of {count(reading.total)}</span>{/if}
    </p>
  {:else if data.away.length && !data.state?.wrong.length}
    <p class="note" data-tip={data.away.map(({ why }) => why).join('\n')}><Glyph state="failed" />{data.away.map(({ tool, since }) => `${tool} does not answer since ${timeOf(since)}`).join(', ')}{data.tasks.length || data.memories.length ? '; what it said before still stands here' : ''}</p>
  {:else if reading && reading.total > 50}
    <p class="note"><Glyph state="running" />Reading what agents wrote, {count(reading.done)} of {count(reading.total)}</p>
  {:else if data.state?.wrong.length}
    <details class="note">
      <summary>{data.state.wrong.length} could not be read{#if data.away.length}{' · '}{data.away.map(({ tool }) => tool).join(', ')} unavailable{/if}</summary>
      <div class="card small">
        {#each data.state.wrong.slice(0, 8) as wrong, n (n)}<p>{wrong}</p>{/each}
        {#each data.away as one (one.tool)}<p>{one.why}</p>{/each}
      </div>
    </details>
  {/if}
{/snippet}

<div class={['shell', { table: board && !alone, phone: phone.current && !alone && !over, screen: board || over, alone, bare: boards.bare, over }]}>
  {#if !phone.current && !board && !over}
    <nav aria-label="Views">
      <a class="way brand" {...intoView('start')} data-tip="Praetorium"><Mark name="praetorium" size={26} /></a>
      {#each views as { key, name }, n (key)}
        <!-- Another click on the view that is open shows or hides its side bar, and the arrow says so. -->
        {const again = $derived(now.key === key && !route.way.length)}
        {const bar = $derived(again && turns())}
        <a class="way" {...intoView(key)} aria-current={now.key === key ? 'page' : undefined} aria-expanded={bar ? side.open : undefined} aria-label={name}
          data-tip="{name}{n < 10 ? `, key ${(n + 1) % 10}` : ''}{bar ? `\n${side.open ? 'Hide' : 'Show'} side bar` : ''}"
          onclick={(event) => again && (event.preventDefault(), bar && turn())}>
          {#if now.key === key}<i data-move="view"></i>{/if}
          <Icon name={key} size={20} />
          {#if key === 'agents' && running}<b data-tip="{running} running">{running}</b>{/if}
          {#if bar}<svg class="arrow" width="5" height="8" viewBox="0 0 5 8" aria-hidden="true"><path d={side.open ? 'M4.200 .8 1 4l3.200 3.200' : 'M.8 .8 4 4 .8 7.200'} /></svg>{/if}
        </a>
      {/each}
      <div class="end"><Network /><Light /></div>
    </nav>
  {/if}
  <div class="main">
    {#if alone}
      {#if copied.text || copied.wrong || data.gone}<div class="said">{@render note()}</div>{/if}
      {#if !boards.bare && !outlined}<Drawer>{@render top()}</Drawer>{/if}
    {:else if board}
      {@render top()}
      {#if phone.current}{@render note()}{/if}
    {:else if over}
      <div class="line">
        {@render home()}
        <Path view={now.name} />
        {@render note()}
        <span class="push"></span>
        {#if besides()}{@render parts()}{/if}
      </div>
    {:else if phone.current}
      <div class="line">
        <Path view={now.name} />
        <span class="push"></span>
        {#if besides()}{@render parts()}{/if}
        <button class="tool" onclick={() => (searching = true)} aria-label="Search"><Icon name="search" size={20} /></button>
      </div>
      {@render note()}
    {:else}
      <header>
        <button class="command" onclick={() => (searching = true)}>
          <Icon name="search" size={16} /><span class="cut">Search tasks, memories, agents and calls</span><kbd>Ctrl K</kbd>
        </button>
        <Loom />
      </header>
      <div class="line">
        <Path view={now.name} />
        {@render note()}
      </div>
    {/if}
    <main class={{ chosen: route.way.length > 0 && !below }}>
      <div class={["place", whole && "away"]}>{#key now.key}<now.view />{/key}</div>
      {#if route.way.length && !below}<Panel />{/if}
    </main>
  </div>
  {#if phone.current && !alone && !over}<Bar {views} now={board ? 'board' : now.key} {running}><Network /><Light /></Bar>{/if}
</div>
<Tip />
{#if boards.pin}<PinTo />{/if}
{#if boards.draft && !outlined}<Leave />{/if}
{#if searching}<Search close={() => (searching = false)} />{/if}

<style>
  /* How far the page is from the left and the lower edge of the window: its cards, and what opens from a corner over them
     (.menu in look.css). */
  .shell {
    --page-left: 58px;
    --page-below: 14px;
    display: grid;
    grid-template-columns: var(--page-left) minmax(0, 1fr);
    height: 100%;
  }
  nav {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 14px 0;
    overflow: auto;
    scrollbar-width: none;
  }
  .way {
    position: relative;
    display: grid;
    place-items: center;
    flex: none;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    color: var(--ink-3);
  }
  .way:hover,
  .way[aria-current] {
    color: var(--ink);
  }
  .way i {
    position: absolute;
    z-index: -1;
    inset: 0;
    border-radius: 12px;
    background: var(--raised);
  }
  .brand {
    margin-bottom: 12px;
  }
  .way b {
    position: absolute;
    top: 1px;
    right: 0;
    min-width: 17px;
    padding: 0 4px;
    border-radius: 99px;
    background: var(--ember);
    color: var(--on-ember);
    font-size: 11px;
    font-weight: 600;
    line-height: 16px;
    text-align: center;
  }
  /* Between the icon and the edge, below the count. */
  .arrow {
    position: absolute;
    top: 20px;
    right: 3px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .end {
    margin-top: auto;
  }
  .main {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
    min-height: 0;
    padding: 12px 14px var(--page-below) 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: 24px;
  }
  .command {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: 0 1 420px;
    min-width: 0;
    height: 40px;
    padding: 0 7px 0 15px;
    border: 1px solid var(--line);
    border-top-color: var(--lamp);
    border-radius: 99px;
    background: var(--card);
    color: var(--ink-3);
  }
  .command:hover {
    border-color: var(--line-strong);
  }
  kbd {
    margin-left: auto;
    padding: 3px 10px;
    border: 1px solid var(--line);
    border-radius: 99px;
    font: 11.5px var(--mono);
    white-space: nowrap;
  }
  .line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    height: 24px;
  }
  .note {
    position: relative;
    display: flex;
    align-items: center;
    gap: 9px;
    color: var(--ink-2);
    white-space: nowrap;
  }
  .note .card {
    position: absolute;
    z-index: 5;
    top: 26px;
    right: 0;
    width: 420px;
    padding: 12px 14px;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  main {
    display: flex;
    flex: 1;
    gap: 12px;
    min-height: 0;
  }
  .place {
    container: place / inline-size;
    flex: 1 1 0;
    min-width: 0;
    min-height: 0;
  }
  .away {
    display: none;
  }
  .screen { grid-template-columns: minmax(0, 1fr) }
  .screen .main { padding: 4px 14px 14px; gap: 4px }
  .screen .line { height: 44px; gap: 6px }
  .screen .way, .screen :global(.open), .screen :global(.tools button) { width: 44px; height: 44px }
  .screen :global(.path h1), .screen :global(.path button) { font-size: 18px }
  .screen :global(.path button) { min-height: 44px }
  .screen :global(.path h1), .screen :global(.path button) { overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
  .screen:not(.phone) :global(#light) { inset: calc(52px + var(--float)) calc(14px + var(--float)) auto auto }
  .screen .line { flex: none }
  .screen .note { min-width: 0; margin-left: 12px; white-space: normal }
  .home { max-width: 50% }
  .screen .line > .pill { flex: none; height: 44px }
  /* A board has the space round its cards itself, the same on all sides. */
  .table .main.main { padding: max(4px, env(safe-area-inset-top)) env(safe-area-inset-right) 0 env(safe-area-inset-left) }
  .table .line { padding-inline: 14px }
  .table main { gap: 0 }
  .table main :global(.panel) { margin: 12px 12px 12px 0 }
  /* A board has a screen that is used by finger, whatever else the machine has. */
  .over :global(:is(.row, .field, .part, .copy, .pill, .states button)) { min-height: 44px }
  .over :global(:is(.row, .part, .pill, .states, .field)) { font-size: 16px }
  .over :global(:is(.copy, .pin)) { min-width: 44px; height: 44px }
  .over :global(.task > :is(svg, i)) { align-self: center; margin-top: 0 }
  .alone .main { position: relative; padding: 0; gap: 0 }
  /* What is opened lies over the cards, so that they stand still, with the space round it that they have: none in a widget. */
  .alone main { position: relative }
  .alone main :global(.panel) { position: absolute; z-index: 3; --round: 12px; inset: var(--round) var(--round) var(--round) auto; width: clamp(400px, 36vw, 640px); max-width: calc(100% - 2 * var(--round)) }
  .bare main :global(.panel) { --round: 0px }
  .alone main :global(.panel.whole) { width: 100% }
  @media (max-width: 1000px) { .alone main :global(.panel) { width: 100% } }
  /* Only for the moment in which there is something to say. */
  .alone .said { position: absolute; z-index: 4; inset: auto 12px 12px; padding: 0; border: 0; background: none }
  .alone .said .note { width: fit-content; max-width: 100%; margin: 0; padding: 10px 14px; border: 1px solid var(--line-strong); border-radius: var(--radius-in); background: var(--raised) }
  /* On a phone the views stand over their bar, which is at the thumb; on its side the bar is at the left. */
  .phone {
    --page-left: 8px;
    --page-below: calc(67px + env(safe-area-inset-bottom));
    display: flex;
    flex-direction: column;
  }
  .phone .main {
    flex: 1;
    gap: 4px;
    padding: 4px 8px 8px;
    padding-top: max(4px, env(safe-area-inset-top));
  }
  .phone .line {
    flex: none;
    gap: 0;
    height: 44px;
  }
  .phone .note {
    flex-wrap: wrap;
    padding: 0 4px 4px;
    white-space: normal;
  }
  /* What could not be read opens over the view, as wide as the screen. */
  .phone .note .card {
    top: 100%;
    left: 0;
    width: auto;
  }
  .tool {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: var(--radius-in);
    color: var(--ink-2);
  }
  @media (min-width: 641px) {
    .phone {
      --page-left: calc(80px + env(safe-area-inset-left));
      --page-below: 8px;
      flex-direction: row-reverse;
    }
    .phone .main {
      padding-right: max(8px, env(safe-area-inset-right));
    }
  }
  @media (max-width: 1000px) {
    .chosen .place {
      display: none;
    }
  }
  @media (max-width: 760px) {
    header :global(.loom),
    kbd {
      display: none;
    }
  }
</style>
