<script lang="ts">
  import { untrack, type Component } from 'svelte'
  import { boards, followBoards, outlined } from './lib/boards.svelte.ts'
  import Arrange from './parts/Arrange.svelte'
  import PinTo from './parts/PinTo.svelte'
  import Boards from './parts/Boards.svelte'
  import { titles } from './lib/grid.ts'
  import { data } from './lib/data.svelte.ts'
  import { onTop } from './lib/layers.svelte.ts'
  import { shine } from './lib/light.svelte.ts'
  import { boxOf, comes } from './lib/move.ts'
  import { label } from './lib/pins.ts'
  import { plugins } from './lib/plugins.svelte.ts'
  import { MENU, SPACE } from './lib/screens.ts'
  import { follow, intoView, ownWindow, route, to } from './lib/route.svelte.ts'
  import { copied, copy, heldBy, here, picks, together } from './lib/picks.svelte.ts'
  import { groupOf } from './lib/named.svelte.ts'
  import { down, isSelecting, letGo, press, release } from './lib/select.ts'
  import { count, timeOf } from './lib/words.ts'
  import { commandKey, mac, optionKey, phone } from './lib/phone.ts'
  import Bar from './parts/Bar.svelte'
  import Copy from './parts/Copy.svelte'
  import Drawer from './parts/Drawer.svelte'
  import Screens from './parts/Screens.svelte'
  import Glyph from './parts/Glyph.svelte'
  import Icon from './parts/Icon.svelte'
  import Keys from './parts/Keys.svelte'
  import Leave from './parts/Leave.svelte'
  import Light from './parts/Light.svelte'
  import Loom from './parts/Loom.svelte'
  import Mark from './parts/Mark.svelte'
  import Network from './parts/Network.svelte'
  import Panel from './parts/Panel.svelte'
  import Path from './parts/Path.svelte'
  import Search from './parts/Search.svelte'
  import Tip from './parts/Tip.svelte'
  import { besides, side, stands, turn, turns } from './parts/Side.svelte'
  import Agents from './views/Agents.svelte'
  import Board from './views/Board.svelte'
  import Code from './views/Code.svelte'
  import Graph from './views/Graph.svelte'
  import History from './views/History.svelte'
  import Memories from './views/Memories.svelte'
  import Objects from './views/Objects.svelte'
  import Plugin from './views/Plugin.svelte'
  import Progress from './views/Progress.svelte'
  import Start from './views/Start.svelte'
  import Tasks from './views/Tasks.svelte'
  import Usage from './views/Usage.svelte'

  const own: { key: string; name: string; view: Component; icon?: string }[] = [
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
  const shortcuts = ['', 'Shift ', optionKey + ' '].flatMap((prefix) => [...'1234567890'].map((digit) => prefix + digit))
  const views = $derived([...own, ...plugins.pages.map((page) => ({ ...page, view: Plugin }))].map((view, i) => ({ ...view, shortcut: shortcuts[i] })))
  const search = commandKey + ' K'
  const searchName = 'Search tasks, memories, agents and calls'
  /** A page of a plugin that is not there says so itself. */
  const lost = $derived(route.view.startsWith('plugin/') && { key: route.view, name: 'Plugin', view: Plugin })
  const board = $derived(route.view === 'board' || !!boards.id || boards.bare)
  const now = $derived(board ? { key: boards.base, name: boards.alone ? (titles[boards.alone] ?? label(boards.alone)) : (boards.current?.name ?? 'Boards'), view: Board } : views.find((view) => view.key === route.view) || lost || own[0])
  const current = $derived(board ? 'board' : now.key)
  /** The cards alone: in a widget, and in a window of the board's own, where the bar comes from the upper edge. */
  const alone = $derived(boards.bare || (board && ownWindow && (!boards.draft || outlined)))
  /** Praetorium's own window for a board has no frame, and gives the page this to close it. */
  const close = (window as { praetoriumClose?: () => void }).praetoriumClose
  /** What was opened from such a board takes its place, without the menu. The way back to it stands in the corner below. */
  const over = $derived(board ? '' : route.board)
  let searching = $state(false)
  onTop('search', () => searching, { show: () => (searching = true), hide: () => (searching = false) })
  onTop('pin', () => !!boards.pin, { hide: () => (boards.pin = '') })
  $effect(shine)
  data.follow()
  // What is asked first waits for the news by itself. When they are heard again, praetorium may have begun anew.
  $effect(() => {
    if (data.heard !== 1) void plugins.read()
  })
  followBoards()

  const running = $derived(data.live.filter((agent) => agent.state === 'running').length)
  const reading = $derived(data.state?.reading)
  const whole = $derived(route.ask('whole') === 'yes' && route.way.length > 0)

  /** In a graph on a phone the chosen thing stands below it (parts/Near), until one opens it. */
  const below = $derived(phone.current && ['graph', 'objects'].includes(now.key) && !whole)

  const chosen = $derived(route.way.length > 0 && !below)
  /** The way back to the board stands at the foot of the view's own parts. Where those are not, the view leaves it a strip. */
  const strip = $derived(!!over && !stands(chosen))
  let foot = $state([0, 0])
  const back = $derived(over ? `--foot-w: ${foot[0]}px; --foot-h: ${foot[1]}px` : '')
  const { lines: card } = $derived(boards)
  const lying = $derived(board ? `--space: ${boards.bare ? 0 : SPACE}px; --b-top: ${card.top}px; --b-right: ${card.right}px; --b-bottom: ${card.bottom}px; --b-room: ${card.room}px; --b-wide: ${card.wide}px; --b-scale: ${card.scale}` : back)

  // What gives way to another view goes out from where it stood, however the page around it has changed by then.
  const page = $derived(now.key)
  let frame = $state<HTMLElement>()
  const standing = () => frame?.querySelector<HTMLElement>(':scope > .place:not([inert])')
  let stood: { element: HTMLElement; x: number; y: number; w: number; h: number } | null | undefined
  $effect.pre(() => {
    void page
    const element = untrack(standing)
    const { x, y } = element ? boxOf(untrack(() => frame!)) : { x: 0, y: 0 }
    // Where it stands, wherever it is on its way there.
    stood = element && { element, x: x + element.offsetLeft, y: y + element.offsetTop, w: element.offsetWidth, h: element.offsetHeight }
  })
  $effect(() => {
    void page
    // One that turns round and comes back stands as the page has it again.
    const back = standing()
    if (back) Object.assign(back.style, { inset: '', width: '', height: '' })
    if (!stood?.element.isConnected || !stood.element.inert) return
    const { x, y } = boxOf(frame!)
    Object.assign(stood.element.style, { inset: `${stood.y - y}px auto auto ${stood.x - x}px`, width: `${stood.w}px`, height: `${stood.h}px` })
  })
  $effect(() => {
    void page
    return () => boards.end()
  })
  /** A page comes over a board, and goes from it. Between two pages nothing slides. */
  const before = { board: false, over: '' }
  $effect(() => void Object.assign(before, { board, over }))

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
    if (event.defaultPrevented || event.isComposing || document.querySelector('dialog[open]') || event.target instanceof HTMLOptionElement) return
    if (boards.draft) {
      if (event.key === 'Escape' && (outlined || route.top === 'arrange') && !boards.saving) {
        // The same key would close at once what asks.
        event.preventDefault()
        if (!boards.letGo()) boards.leave()
      }
      return
    }
    const typing = event.target instanceof HTMLElement && (event.target.matches('input, select, textarea') || event.target.isContentEditable)
    if (event.key === 'Escape') {
      // It closes only what lies on top, and that closes by itself.
      if (route.top) return
      if (typing) (event.target as HTMLElement).blur()
      else if (picks.all.length) picks.clear()
      else route.back(route.way.length - 1)
      return
    }
    // On a Mac Control-K cuts to the end of the line in a field.
    if (mac && event.ctrlKey) return
    const command = event.ctrlKey || event.metaKey
    if ((typing && !command) || (event.altKey && event.shiftKey)) return
    // Shift and Alt can change the character (Shift+1 gives !). Read the number row by position.
    const prefix = event.shiftKey ? 'Shift ' : event.altKey ? optionKey + ' ' : ''
    const digit = /^Digit\d$/.test(event.code) ? event.code.at(-1) : event.key
    const view = !command && views[shortcuts.indexOf(prefix + digit)]
    if (view) {
      event.preventDefault()
      route.visit(view.key)
    } else if (!event.altKey && (command ? event.key === 'k' : event.key === '/')) {
      event.preventDefault()
      searching = true
    } else if (command || event.altKey) return
    else if (event.key === 'c' && !isSelecting()) {
      const own = heldBy(document.activeElement)?.line ?? here.line
      if (picks.all.length) copy(together(lines()))
      else if (own) copy(own())
    } else if (event.key === 'j' || event.key === 'k') step(event.key === 'j' ? 1 : -1)
  }
</script>

<svelte:window onkeydown={key} onclick={follow} onkeydowncapture={byKeys} onpointerdowncapture={(event) => (byHand(), press(event))} onpointerupcapture={release} onpointercancelcapture={release} onmousedowncapture={down} onclickcapture={letGo} />

{#snippet parts()}<button class="tool" popovertarget="side" aria-label="Parts of {now.name}"><Icon name="side" size={20} /></button>{/snippet}

{#snippet heading()}
  {#if ownWindow && !phone.current}<a class="way" {...intoView('start')} aria-label="Start"><Mark name="praetorium" size={26} /></a>{/if}
  <Path view={now.name} />
{/snippet}

{#snippet controls()}
  {#if boards.current}<Arrange />{/if}
  {#if !boards.draft || outlined}<Boards />{#if alone || !phone.current}<Light named />{/if}{/if}
{/snippet}

{#snippet note()}
  {#if boards.pinned}
    <p class="note" role="status"><Icon name="pin" /><span class="cut">Pinned to {boards.pinned}</span></p>
  {:else if copied.text || copied.wrong}
    <p class="note" role="status"><Glyph state={copied.wrong ? 'failed' : 'chosen'} /><span class="cut">{copied.wrong || `Copied: ${copied.text}`}</span></p>
  {:else if picks.all.length}
    <p class="note">{picks.all.length} chosen<Copy all={lines} n={picks.all.length} chosen />
      <button class="pill tight" onclick={() => (route.open(groupOf(picks.all.map((pick) => pick.thing)), false), picks.clear())}>Open together</button>
      <button class="pill tight" onclick={() => picks.clear()} data-tip="Let go" data-shortcut="Escape">Let go</button></p>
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

<div class={['shell', { table: board && !alone, phone: phone.current && !alone && !over, screen: board || over, alone, bare: boards.bare, over }]} style:--menu-width="{MENU}px">
  {#if !phone.current && !route.board}
    <nav aria-label="Views" inert={outlined}>
      <a class="way brand" {...intoView('start')} data-tip="Praetorium" data-shortcut={views[0].shortcut}><Mark name="praetorium" size={26} /></a>
      {#each views as { key, name, icon, shortcut } (key)}
        <!-- Another click on the view that is open shows or hides its side bar, and the arrow says so. -->
        {const again = $derived(current === key && !route.way.length)}
        {const bar = $derived(again && turns())}
        <a class="way" {...intoView(key)} aria-current={current === key ? 'page' : undefined} aria-expanded={bar ? side.open : undefined} aria-label={name}
          data-tip="{name}{bar ? `\n${side.open ? 'Hide' : 'Show'} side bar` : ''}" data-shortcut={shortcut}
          onclick={(event) => again && (event.preventDefault(), bar && turn())}>
          {#if current === key}<i data-move="view"></i>{/if}
          <Icon name={key} size={20} d={icon} />
          {#if key === 'agents' && running}<b data-tip="{running} active">{running}</b>{/if}
          {#if bar}<svg class="arrow" width="5" height="8" viewBox="0 0 5 8" aria-hidden="true"><path d={side.open ? 'M4.200 .8 1 4l3.200 3.200' : 'M.8 .8 4 4 .8 7.200'} /></svg>{/if}
        </a>
      {/each}
      <div class="end"><Network />{#if !board}<Light />{/if}</div>
    </nav>
  {/if}
  <div class="main">
    {#if alone}
      {#if !boards.bare && !outlined}
        <Drawer>
          <div class="line pulled">
            <div class="heading">{@render heading()}</div>
            <div class="choices">{@render controls()}<Screens /></div>
            {#if close}<button class="close" aria-label="Close" data-tip="Close" onclick={() => close()}><Icon name="close" size={24} /></button>{/if}
          </div>
        </Drawer>
      {/if}
    {:else if board}
      <div class={['line', { arranging: boards.draft && !outlined }]} inert={outlined}>
        {@render heading()}
        {#if !phone.current}{@render note()}{/if}
        <span class="push"></span>
        {@render controls()}
      </div>
      {#if phone.current}{@render note()}{/if}
    {:else if phone.current && !over}
      <div class="line">
        <Path view={now.name} />
        <span class="push"></span>
        {#if besides()}{@render parts()}{/if}
        <button class="tool" onclick={() => (searching = true)} aria-label="Search" data-tip={searchName} data-shortcut={search}><Icon name="search" size={20} /></button>
      </div>
      {@render note()}
    {:else if !over}
      <header>
        <button class="command field" onclick={() => (searching = true)} data-tip={searchName} data-shortcut={search}>
          <Icon name="search" size={16} /><span class="cut">{searchName}</span><Keys keys={search} />
        </button>
        <Loom />
      </header>
      <div class="line">
        <Path view={now.name} />
        {@render note()}
      </div>
    {/if}
    <main aria-label={now.name} bind:this={frame}>
      {#key now.key}
        <div class={['place', { chosen, whole, over, strip, beside: !board && !over }]} style={back} transition:comes={{ still: before.board === board || !(before.over || over) }}><now.view /></div>
      {/key}
      {#if chosen}<Panel on={{ board, over: !!over, strip }} style={lying} />{/if}
      {#if over}
        <div class="way-back" transition:comes bind:offsetWidth={foot[0]} bind:offsetHeight={foot[1]}>
          <a class={['pill', { tasks: now.key === 'tasks' }]} aria-label="Go back" href={to(over)} onclick={(event) => { event.preventDefault(); route.toBoard() }}><Icon name="back" size={16} /><span>Go back</span></a>
          {#if besides()}{@render parts()}{/if}
        </div>
      {/if}
      {#if (alone || over) && (copied.text || copied.wrong || data.gone || (over && picks.all.length))}<div class="said">{@render note()}</div>{/if}
    </main>
  </div>
  {#if phone.current && !alone && !over}<Bar {views} now={current} {running}><Network /><Light /></Bar>{/if}
</div>
<Tip />
{#if boards.pin}<PinTo />{/if}
{#if boards.draft && !outlined}<Leave />{/if}
{#if searching}<Search close={() => (searching = false)} />{/if}

<style>
  /* How far the page is from the left and the lower edge of the window: its cards, and what opens from a corner over them
     (.menu in look.css). */
  .shell {
    --page-left: var(--menu-width);
    --page-below: 14px;
    --page-right: 14px;
    /* What is opened beside a view: never so narrow that its lines break after a few words. */
    --least: 400px;
    --panel: clamp(var(--least), 36vw, 640px);
    overflow: clip;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    height: 100%;
  }
  nav {
    width: var(--page-left);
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
    grid-column: 2;
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
    min-height: 0;
    padding: 12px var(--page-right) var(--page-below) 0;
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
  }
  .command .cut { margin-right: auto }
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
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .place {
    container: place / inline-size;
    position: absolute;
    inset: 0;
    transition: visibility 0s;
  }
  .beside.chosen {
    right: calc(var(--panel) + 12px);
  }
  /* What the panel covers whole is out of reach as soon as the panel lies on it. */
  .whole {
    visibility: hidden;
    transition-delay: var(--travel);
  }
  .screen .main { padding: 4px 14px 14px; gap: 4px }
  .screen .line { height: var(--tap); gap: 6px }
  .screen .line .way, .screen :global(.open), .screen :global(.tools button) { width: 44px; height: 44px }
  .screen :global(.path h1), .screen :global(.path button) { font-size: 18px }
  .screen :global(.path button) { min-height: 44px }
  .screen :global(.path h1), .screen :global(.path button) { overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
  /* Each menu sits under its button, even on a second line. The menus that Forward can open again
     name their anchors, since in that case there is no click to tell the browser which button it was. */
  :global(#app) .screen .line :global(.menu) {
    --float: 8px;
    position-area: bottom;
    inset: var(--float);
    max-height: calc(100% - 2 * var(--float));
  }
  .screen .line { flex: none }
  /* A board is used by finger, whatever else the machine has. */
  .screen :global(#light .row), .screen .line :global(.pill:not(.tight)) { height: var(--tap) }
  .screen .note { min-width: 0; margin-left: 12px; white-space: normal }
  /* Equal sides keep the controls in the middle even with a long name or no Close. */
  .screen .pulled { display: grid; grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr); height: auto }
  .heading { display: flex; align-items: center; gap: inherit }
  .close {
    display: grid;
    place-items: center;
    justify-self: end;
    width: var(--tap);
    height: var(--tap);
    border-radius: var(--radius-in);
    color: var(--red);
    border: 1px solid color-mix(in srgb, currentColor 30%, var(--line));
    background: color-mix(in srgb, currentColor 8%, transparent);
  }
  .close:hover { background: color-mix(in srgb, currentColor 16%, transparent) }
  @media (max-width: 640px) {
    .screen .pulled { grid-template-columns: minmax(0, 1fr) auto; row-gap: 14px }
    .pulled .choices { grid-area: 2 / 1 / 3 / -1; justify-self: center }
    .pulled .choices:has(> :global(button:nth-of-type(4))) { grid-auto-flow: row; grid-template-columns: 1fr 1fr }
  }
  /* A board has the space round its cards itself, the same on all sides. */
  .table { --page-right: env(safe-area-inset-right, 0px) }
  .table .main.main { padding: max(4px, env(safe-area-inset-top)) env(safe-area-inset-right) 0 env(safe-area-inset-left) }
  .table .line { padding-inline: 14px }
  /* A board has a screen that is used by finger, whatever else the machine has. */
  .over :global(:is(.row, .field, .part, .copy, .pill, .states button)) { min-height: 44px }
  .over :global(:is(.row, aside.scroll, .part, .pill, .states, .field)) { font-size: 16px }
  .over :global(:is(.copy, .pin)) { min-width: 44px; height: 44px }
  .over :global(.task > :is(svg, i)) { align-self: center; margin-top: 0 }
  .alone, .shell.over { --page-right: 0px }
  :is(.alone, .shell.over) .main { padding: 0; gap: 0 }
  /* A page that lies over a board has the space round it that the cards have, and the way back stands in its corner. */
  main > .over, main > :global(.panel.over) { --left: 12px; --low: 12px }
  .place.over { z-index: 1; background: var(--ground); --away-x: 100vw; inset: max(12px, env(safe-area-inset-top)) 12px var(--low) var(--left) }
  .over.chosen { right: calc(var(--panel) + 24px) }
  .place.over:not(.strip) :global(aside.scroll) { margin-bottom: calc(var(--foot-h) + 12px) }
  .way-back { --away-x: calc(-100% - 12px); --away-y: calc(100% + 12px); position: absolute; z-index: 2; left: max(12px, env(safe-area-inset-left)); bottom: max(12px, env(safe-area-inset-bottom)); display: flex; gap: 4px }
  .way-back .pill { height: 44px; background: var(--ground) }
  /* The strip is taken from the longer side of the window. */
  @media (orientation: landscape) {
    main > .strip, main > :global(.panel.strip) { --left: calc(var(--foot-w) + 24px) }
    .way-back { flex-direction: column-reverse }
  }
  @media (orientation: landscape) and (max-width: 400px) {
    .way-back .tasks { width: 44px; padding: 0; justify-content: center }
    .way-back .tasks span { display: none }
  }
  @media (orientation: portrait) {
    main > .strip, main > :global(.panel.strip) { --low: calc(var(--foot-h) + 24px) }
  }
  /* Only for the moment in which there is something to say. */
  .said { position: absolute; z-index: 4; inset: auto 12px 12px; padding: 0; border: 0; background: none }
  .said .note { width: fit-content; max-width: 100%; margin: 0; padding: 10px 14px; border: 1px solid var(--line-strong); border-radius: var(--radius-in); background: var(--raised) }
  .over .said .note { margin-left: auto }
  /* On a phone the views stand over their bar, which is at the thumb; on its side the bar is at the left. */
  .phone {
    --page-left: 8px;
    --page-right: 8px;
    --page-below: calc(67px + env(safe-area-inset-bottom));
    display: flex;
    flex-direction: column;
  }
  .phone .main {
    flex: 1;
    gap: 4px;
    padding: 4px var(--page-right) 8px 8px;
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
    .phone {
      --page-right: max(8px, env(safe-area-inset-right));
    }
  }
  @media (max-width: 1000px) {
    .screen .line.arranging {
      height: auto;
      flex-wrap: wrap;
      gap: 4px;
    }
    .arranging :global(.path), .arranging .note { flex: 1 }
    .arranging .push { display: none }
    .place.chosen {
      right: 0;
      visibility: hidden;
      transition-delay: var(--travel);
    }
    .over.chosen {
      right: 12px;
    }
  }
  @media (max-width: 760px) {
    header :global(.loom),
    .command :global(.keys) {
      display: none;
    }
  }
</style>
