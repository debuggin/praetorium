<script lang="ts">
  // For which screen the board is laid out, and how that stands.
  import { boards } from '../lib/boards.svelte.ts'
  import { popover } from '../lib/layers.svelte.ts'
  import { LEAST } from '../lib/grid.ts'
  import { choose, known, OWN, scaleOf, scales, SPACE, turn, upright } from '../lib/screens.ts'
  import Icon from './Icon.svelte'
  let list = $state<HTMLDivElement>()
  const screen = $derived(boards.draft?.screen)
  /** That of the chosen monitor; before one is chosen, the one it will be chosen with. */
  let picked = $state(1)
  const scale = $derived((screen && scaleOf(screen)) ?? picked)
  /** Only of a monitor is the size known in its own points, of which a scale leaves the browser fewer. All other sizes are
      what the browser has already. Before a screen is chosen, it is the scale a monitor will be chosen with. */
  const scaled = $derived(!screen || scaleOf(screen) !== null)
  const system = /Win/.test(navigator.userAgent) ? 'Scale set in Windows' : 'Scale of the system'
  function enlarge(by: number) {
    picked = by
    const one = known.find(({ name }) => name === screen?.name)
    if (screen && one?.monitor) boards.lay(choose(one, screen, by))
  }
  const ways = ['width', 'height'] as const
  /** On a screen of its own a board needs room for one card at least. */
  const least = { width: LEAST[0] + 2 * SPACE, height: LEAST[1] + 2 * SPACE }
  const before = $derived({ width: screen?.width ?? innerWidth, height: screen?.height ?? innerHeight })
  function own(way: (typeof ways)[number], field: HTMLInputElement) {
    if (field.value && field.checkValidity()) boards.lay({ name: OWN, ...before, [way]: field.valueAsNumber })
    else field.value = String(before[way])
  }
  const size = (width: number, height: number) => `${width} × ${height}`
</script>

<button class="pill" popovertarget="size" aria-label="Lay out for {screen?.name ?? 'this window'}">
  <Icon name="system" /><span class="cut">{screen?.name ?? 'This window'}</span>{#if screen}<span class="quiet">{size(screen.width, screen.height)}</span>{/if}
</button>
<div class="menu card" id="size" popover bind:this={list} {@attach popover('size')} role="group" aria-label="Lay out for">
  <button class="row" aria-pressed={!screen} aria-current={!screen || undefined} onclick={() => { boards.lay(null); list?.hidePopover() }}>This window</button>
  {#each known as one (one.name)}
    {const is = $derived(screen?.name === one.name)}
    {const as = $derived(choose(one, screen, scale))}
    <button class={['row', { part: one.short }]} aria-pressed={is} aria-current={is || undefined} onclick={() => { boards.lay(as); list?.hidePopover() }}>
      {one.short ?? one.name}<span class="push quiet">{size(as.width, as.height)}</span>
    </button>
  {/each}
  <div class={['more', 'first', { own: screen?.name === OWN }]} role="group" aria-label={OWN}>
    <span class="what">{OWN}</span>
    {#each ways as way (way)}
      {#if way === 'height'}<span class="quiet">×</span>{/if}
      <input class="field" type="number" inputmode="numeric" step="1" min={least[way]} max="65535" aria-label="Own {way}" value={before[way]}
        onclick={(event) => event.currentTarget.select()} onchange={(event) => own(way, event.currentTarget)} />
    {/each}
  </div>
  <div class="more" role="group" aria-label={system}>
    <span class="what">{system}</span>
    {#each scales as by (by)}<button class="pill" disabled={!scaled} aria-pressed={scaled && scale === by} onclick={() => enlarge(by)}>{by * 100}%</button>{/each}
  </div>
</div>
{#if screen}
  {const stands = $derived(upright(screen))}
  <div class="ways" role="group" aria-label="How it stands">
    {#each [['Landscape', false], ['Portrait', true]] as const as [name, way] (name)}
      <button class="pill" aria-pressed={stands === way} onclick={() => stands !== way && boards.lay(turn(screen))}>{name}</button>
    {/each}
  </div>
{/if}

<style>
  .pill { height: 44px; min-width: 0 }
  .pill :global(svg), .pill .quiet { flex: none }
  @media (max-width: 1000px) {
    .pill { padding-inline: 10px }
    .pill .quiet { display: none }
  }
  #size {
    inset: calc(52px + var(--float)) calc(14px + var(--float)) auto auto;
    max-height: calc(100% - 66px - 2 * var(--float));
    width: min(380px, 88vw);
  }
  .row, .more { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 44px; padding: 8px 12px; border-radius: var(--radius-in) }
  .part { padding-left: 32px }
  .first { margin-top: 6px; border-top: 1px solid var(--line-strong); border-radius: 0 }
  .own { box-shadow: inset 2px 0 var(--ember) }
  .what { margin-right: auto }
  .field { width: 84px; height: 44px; appearance: textfield }
  .field::-webkit-inner-spin-button { display: none }
  .more .pill { padding-inline: 12px }
  .ways { display: flex; flex: none }
  .ways .pill:first-child { border-radius: 99px 0 0 99px }
  .ways .pill:last-child { border-radius: 0 99px 99px 0; margin-left: -1px }
</style>
