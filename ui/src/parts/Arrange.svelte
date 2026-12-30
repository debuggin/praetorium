<script lang="ts">
  import { tick } from 'svelte'
  import { boards, local, outlined } from '../lib/boards.svelte.ts'
  import { popover } from '../lib/layers.svelte.ts'
  import { travel } from '../lib/move.ts'
  import { label } from '../lib/pins.ts'
  import { plugins } from '../lib/plugins.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import { titles } from '../lib/grid.ts'
  import Icon from './Icon.svelte'
  import Size from './Size.svelte'
  const hints = { content: 'Gives each card the size its content needs', equal: 'Gives all cards the same size', nothing: 'By content and all alike are the same here' }
  /** Looked up when somebody comes to the button, and not at each step of a card. */
  let hint = $state(hints.content)
  const look = () => (hint = hints[boards.nextAuto || 'content'])
  /** What is open goes first, and from another page one comes to the cards: the step back is one from the board, and not one
      from arranging it. */
  let waits = $state(false)
  function begin() {
    waits = true
    if (boards.at) boards.turn(0)
    else route.back(0)
  }
  $effect(() => {
    if (!waits || route.way.length || boards.at) return
    waits = false
    void tick().then(() => boards.arrange())
  })
  let tray = $state<HTMLDivElement>()
  const available = $derived([...new Set([...Object.keys(titles), ...plugins.cards, ...(boards.draft?.shelf ?? [])])]
    .filter((source) => !boards.cards.some((card) => card.source === source)))
  /** The pages beside the cards, and those that plugins offer besides. */
  const pages = $derived(boards.draft?.pages ?? [])
  const others = $derived(plugins.boards.filter((source) => !pages.includes(source)))
  const sooner = (n: number) => boards.choose(pages.toSpliced(n - 1, 2, pages[n], pages[n - 1]))
</script>

{#if boards.draft && !outlined}
  <span class="hint cut quiet">Drag or use arrow keys to move and resize</span>
  <Size />
  <div class="actions">
    <button class="pill" data-tip={hint} disabled={!boards.cards.length}
      onpointerenter={look} onfocus={look} onclick={() => { boards.auto(); look() }}>Auto</button>
    <button class="pill" popovertarget="tray">Add card</button>
    {#if pages.length || others.length}<button class="pill" popovertarget="pages">Pages</button>{/if}
    <button class="pill" disabled={boards.saving} onclick={() => boards.cancel()}>Cancel</button>
    <button class="pill on" disabled={boards.saving} onclick={() => boards.done()}>Done</button>
  </div>
  <div class="menu card" id="tray" popover bind:this={tray} {@attach popover('tray')}>
    {#each available as source (source)}
      <button class="row" onclick={() => { boards.add(source); tray?.hidePopover() }}>{label(source)}</button>
    {:else}<p class="quiet">Every card is on the board. Pin more from a list or a detail.</p>{/each}
  </div>
  {#if pages.length || others.length}
    <div class="menu card" id="pages" popover {@attach popover('pages')} role="group" aria-label="Pages of the board">
      <p class="quiet">One swipes to them from the cards, in this order.</p>
      {#each pages as source, n (source)}
        {const name = $derived(plugins.title(source, 'pages'))}
        <div class="page" data-move="page {source}">
          <span class="cut">{name}</span>
          <button aria-label="{name} sooner" disabled={!n} onclick={() => travel(() => sooner(n))}><i class="up"><Icon name="back" /></i></button>
          <button aria-label="{name} later" disabled={n === pages.length - 1} onclick={() => travel(() => sooner(n + 1))}><i class="down"><Icon name="back" /></i></button>
          <button aria-label="Take off {name}" onclick={() => boards.choose(pages.filter((one) => one !== source))}><Icon name="close" /></button>
        </div>
      {/each}
      {#each others as source (source)}
        <button class="row" onclick={() => boards.choose([...pages, source])}>Add {plugins.title(source, 'pages')}</button>
      {/each}
    </div>
  {/if}
{:else if local}
  <button class="pill" onclick={begin}>Arrange</button>
{/if}

<style>
  .pill { flex: none }
  .actions { display: flex; flex-wrap: wrap; justify-content: space-between; gap: inherit; flex: none; max-width: 100% }
  /* Where the bar is short, the hint gives way before all else. */
  .hint { flex: 0 1000 auto; margin-right: 10px }
  .on { color: var(--ember) }
  [popovertarget="tray"] { anchor-name: --tray }
  [popovertarget="pages"] { anchor-name: --pages }
  #tray { position-anchor: --tray }
  #pages { position-anchor: --pages }
  #tray, #pages {
    width: min(320px, 88vw);
    overflow-wrap: anywhere;
  }
  .row { display: block; width: 100%; min-height: 44px; padding: 8px 12px; border-radius: var(--radius-in) }
  p { padding: 12px }
  .page { display: flex; align-items: center; min-height: 44px; padding-left: 12px }
  .page .cut { flex: 1 }
  .page button { display: grid; flex: none; place-items: center; width: 44px; height: 44px; border-radius: var(--radius-in); color: var(--ink-2) }
  .page button:disabled { opacity: 0.35; cursor: default }
  .up { rotate: 90deg }
  .down { rotate: -90deg }
  @media(max-width: 1000px) {
    .actions { flex-grow: 1 }
    .hint { display: none }
    .actions .pill { padding-inline: 10px }
  }
</style>
