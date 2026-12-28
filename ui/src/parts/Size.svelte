<script lang="ts">
  // For which screen the board is laid out, and how that stands.
  import { boards } from '../lib/boards.svelte.ts'
  import { choose, known, turn, upright } from '../lib/screens.ts'
  import Icon from './Icon.svelte'
  let list = $state<HTMLDivElement>()
  const screen = $derived(boards.draft?.screen)
  const size = (width: number, height: number) => `${width} × ${height}`
</script>

<button class="pill" popovertarget="size" aria-label="Lay out for {screen?.name ?? 'this window'}">
  <Icon name="system" /><span class="cut">{screen?.name ?? 'This window'}</span>{#if screen}<span class="quiet">{size(screen.width, screen.height)}</span>{/if}
</button>
<div class="menu card" id="size" popover bind:this={list} role="group" aria-label="Lay out for">
  <button class="row" aria-pressed={!screen} aria-current={!screen || undefined} onclick={() => { boards.lay(null); list?.hidePopover() }}>This window</button>
  {#each known as one (one.name)}
    {const is = $derived(screen?.name === one.name)}
    {const as = $derived(choose(one, screen))}
    <button class={['row', { part: one.short }]} aria-pressed={is} aria-current={is || undefined} onclick={() => { boards.lay(as); list?.hidePopover() }}>
      {one.short ?? one.name}<span class="push quiet">{size(as.width, as.height)}</span>
    </button>
  {/each}
</div>
{#if screen}
  {const stands = $derived(upright(screen))}
  <div class="ways" role="group" aria-label="How it stands">
    {#each [['Across', false], ['Upright', true]] as const as [name, way] (name)}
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
  .row { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 44px; padding: 8px 12px; border-radius: var(--radius-in) }
  .part { padding-left: 32px }
  .ways { display: flex; flex: none }
  .ways .pill:first-child { border-radius: 99px 0 0 99px }
  .ways .pill:last-child { border-radius: 0 99px 99px 0; margin-left: -1px }
</style>
