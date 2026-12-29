<script lang="ts">
  import { tick } from 'svelte'
  import { boards, local, outlined } from '../lib/boards.svelte.ts'
  import { popover } from '../lib/layers.svelte.ts'
  import { label } from '../lib/pins.ts'
  import { plugins } from '../lib/plugins.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import { titles } from '../lib/grid.ts'
  import Size from './Size.svelte'
  const hints = { content: 'Gives each card the size its content needs', equal: 'Gives all cards the same size', nothing: 'By content and all alike are the same here' }
  /** Looked up when somebody comes to the button, and not at each step of a card. */
  let hint = $state(hints.content)
  const look = () => (hint = hints[boards.nextAuto || 'content'])
  /** What is open goes first: its step back is one from the board, and not one from arranging it. */
  let waits = $state(false)
  function begin() {
    waits = true
    route.back(0)
  }
  $effect(() => {
    if (!waits || route.way.length) return
    waits = false
    void tick().then(() => boards.arrange())
  })
  let tray = $state<HTMLDivElement>()
  const available = $derived([...new Set([...Object.keys(titles), ...plugins.cards, ...(boards.draft?.shelf ?? [])])]
    .filter((source) => !boards.cards.some((card) => card.source === source)))
</script>

{#if boards.draft && !outlined}
  <span class="hint cut quiet">Drag or use arrow keys to move and resize</span>
  <Size />
  <button class="pill" data-tip={hint} disabled={!boards.cards.length}
    onpointerenter={look} onfocus={look} onclick={() => { boards.auto(); look() }}>Auto</button>
  <button class="pill" popovertarget="tray">Add card</button>
  <div class="menu card" id="tray" popover bind:this={tray} {@attach popover('tray')}>
    {#each available as source (source)}
      <button class="row" onclick={() => { boards.add(source); tray?.hidePopover() }}>{label(source)}</button>
    {:else}<p class="quiet">Every card is on the board. Pin more from a list or a detail.</p>{/each}
  </div>
  <button class="pill" disabled={boards.saving} onclick={() => boards.cancel()}>Cancel</button>
  <button class="pill on" disabled={boards.saving} onclick={() => boards.done()}>Done</button>
{:else if local}
  <button class="pill" onclick={begin}>Arrange</button>
{/if}

<style>
  .pill { height: 44px; flex: none }
  /* Where the bar is short, the hint gives way before all else. */
  .hint { flex: 0 1000 auto; margin-right: 10px }
  .on { color: var(--ember) }
  #tray {
    inset: calc(52px + var(--float)) calc(14px + var(--float)) auto auto;
    width: min(320px, 88vw);
    overflow-wrap: anywhere;
  }
  .row { display: block; width: 100%; min-height: 44px; padding: 8px 12px; border-radius: var(--radius-in) }
  p { padding: 12px }
  @media(max-width: 1000px) {
    .hint { display: none }
    .pill { padding-inline: 10px }
  }
</style>
