<script lang="ts">
  import { untrack } from 'svelte'
  import { alone, columns, shape, titles } from '../lib/grid.ts'
  import Handles from '../parts/Handles.svelte'
  import { boards, outlined, rememberScreen, type Card } from '../lib/boards.svelte.ts'
  import { followLoad } from '../lib/usage.svelte.ts'
  import Pinned from '../cards/Pinned.svelte'
  import Crew from '../cards/Crew.svelte'
  import Day from '../cards/Day.svelte'
  import Queue from '../cards/Queue.svelte'
  import Utilisation from '../cards/Utilisation.svelte'
  import Waiting from '../cards/Waiting.svelte'
  import { comes, sideOf } from '../lib/move.ts'
  import Outline from '../parts/Outline.svelte'
  import Pages from '../parts/Pages.svelte'
  import PluginPlace from '../parts/PluginPlace.svelte'
  import { read } from '../lib/plugins.svelte.ts'
  import { visits } from '../lib/store.ts'
  import { isPhone, phone, touch } from '../lib/phone.ts'
  import { ownWindow } from '../lib/route.svelte.ts'
  import { drawnAt, isWidget, narrowHeight, seenOn, SPACE, within } from '../lib/screens.ts'
  const kinds: Partial<Record<string, typeof Crew>> = { waiting: Waiting, crew: Crew, queue: Queue, day: Day, load: Utilisation }
  const needsLoad = $derived(boards.cards.some(({ source }) => ['load', 'list:loaded', 'chart:cpu', 'chart:memory', 'chart:gpu', 'chart:disks'].includes(source)))
  followLoad(() => needsLoad && boards.sees(0))
  let width = $state(0)
  let height = $state(0)
  const area = (card: Card) => `${card.y + 1} / ${card.x + 1} / span ${card.h} / span ${card.w}`
  const landing = $derived(boards.grip?.now.find((card) => card.source === boards.grip!.source))
  const fixed = $derived(boards.alone !== null || !!(boards.draft ?? boards.current)?.cards)
  const screen = $derived(outlined ? null : boards.draft?.screen)
  // A board that was laid out for a screen looks everywhere as Arrange shows it: it has the size it has on that screen, and
  // only the whole is drawn larger or smaller. So neither the window nor the browser's zoom changes a line in it.
  const meant = $derived(outlined || boards.draft ? null : boards.current?.screen)
  // Turning a phone sideways still leaves too little room for four columns.
  const stack = $derived(phone.current && !ownWindow && !boards.bare && !fixed && !meant && !outlined)
  const scrolls = $derived(boards.alone === null && (width <= 680 || stack))
  const own = $derived(meant && within(meant, touch))
  /** With the space round the cards. Only where another program frames the board it has none. */
  const whole = $derived(!own || !meant ? null : !isWidget(meant) ? seenOn(meant, touch) : boards.bare ? own : (own.map((points) => points + 2 * SPACE) as [number, number]))
  let across = $state(0)
  let down = $state(0)
  const scale = $derived(whole ? drawnAt(whole, [across, down]) : 1)
  $effect(() => {
    if (screen || !width || !height) return
    const room = [width, height] as const
    untrack(() => boards.measured(...room))
  })
  $effect(() => {
    if (!outlined && boards.current && !fixed && width && height) visits.setItem('board.shape.' + boards.id, shape(width, height))
  })
  let around = $state<HTMLElement>()
  let room = $state<HTMLElement>()
  let tiles = $state<HTMLElement>()
  /** How far each card is from being out of sight, on the side it comes from. */
  let away = $state.raw(new Map<string, [number, number]>())
  $effect(() => {
    void [across, down, scale, width, height, boards.cards]
    if (!around || !room || !tiles) return
    const [frame, own] = [around, room].map((one) => one!.getBoundingClientRect())
    const size = { w: tiles.offsetWidth, h: tiles.offsetHeight }
    // In the points of the cards, as they lie when nothing moves.
    const all = [...tiles.querySelectorAll<HTMLElement>('.tile')].map((tile) => ({ name: tile.dataset.glide!, box: { x: tile.offsetLeft, y: tile.offsetTop, w: tile.offsetWidth, h: tile.offsetHeight } }))
    const [beside, over] = [(own.left - frame.left) / scale, (own.top - frame.top) / scale]
    away = new Map(all.map(({ name, box: { x, y, w, h } }) => {
      const [right, below] = sideOf({ x, y, w, h }, size)
      return [name, [right < 0 ? -(x + w + beside) : right && size.w - x + beside, below < 0 ? -(y + h + over) : below && size.h - y + over]]
    }))
    const { last, before } = columns(all.map(({ box }) => box))
    boards.lines = {
      top: own.top - frame.top, right: frame.right - own.right, bottom: frame.bottom - own.bottom, room: own.width, scale,
      wide: before ? (last + before / 2) * scale : own.width,
    }
  })
  /** What Arrange shows is the board as it is, so there nothing comes or goes, nor when it has been arranged in its outline. */
  let framed = false
  $effect(() => void (framed = !!screen))
  const still = () => !!boards.draft || framed || boards.turning
  $effect(() => outlined ? undefined : rememberScreen(boards.current?.id ?? ''))
</script>

{#snippet page(source: string, n: number)}
  {const { plugin, name } = $derived(read(source.slice('plugin:'.length)))}
  <!-- Its content goes by the room there is, so it fills any window, whatever screen the cards were laid out for. -->
  <div class={['around further', { spaced: !boards.bare }]} style:--space="{SPACE}px">
    <PluginPlace {plugin} kind="pages" {name} words={boards.words(source)} page={{ n, say: (words, step) => boards.say(source, words, step) }} />
  </div>
{/snippet}

{#snippet cards()}
<div class={['around', { spaced: !boards.bare }]} style:--space="{SPACE}px" bind:this={around} bind:clientWidth={across} bind:clientHeight={down}>
<div bind:this={room} class={['room', { scrolls, drawn: own, large: meant && !isPhone(meant.width, meant.height) }]} style:width={own && `${own[0]}px`} style:height={own && `${own[1]}px`} style:scale={own && scale}>
  {#if boards.error}
    <p role="alert">{boards.error}</p>
  {:else if boards.id && !boards.current}
    <p>{boards.ready ? 'This board no longer exists. Choose another in Boards.' : 'Opening board'}</p>
  {:else if boards.alone === ''}
    <div class="none">
      <p>There is no card of this name.</p>
      {#each Object.entries(alone) as [name, source] (name)}<a class="row" href="#/card/{name}">{titles[source]}</a>{/each}
    </div>
  {:else if screen}
    <Outline {screen} />
  {:else}
    <div class={['cards', { fixed, alone: boards.alone }]} style:--grow={boards.grow} style:--narrow="{narrowHeight(boards.cards.length)}px" bind:this={tiles} bind:clientWidth={width} bind:clientHeight={height}>
      {#each boards.cards as card (card.source)}
        {const Kind = $derived(kinds[card.source])}
        {const held = $derived(boards.grip?.source === card.source ? boards.grip.box : null)}
        <div class={['tile', card.source === 'list:loaded' ? 'loaded' : Kind && card.source, { held }]} data-glide={card.source}
          style:--away-x="{away.get(card.source)?.[0] ?? 0}px" style:--away-y="{away.get(card.source)?.[1] ?? 0}px" transition:comes|global={{ still: still() }}
          style:grid-area={fixed ? area(held ? boards.grip!.from : card) : undefined}>
          <div class="sheet" style:translate={held && `${held.x}px ${held.y}px`} style:width={held && `${held.w}px`} style:height={held && `${held.h}px`}>
            <div class="body" inert={!!boards.draft}>
              {#if Kind}<Kind />{:else}<Pinned source={card.source} />{/if}
            </div>
            {#if boards.draft}<Handles {card} />{/if}
          </div>
        </div>
      {:else}
        <p class="empty quiet">{boards.draft ? 'Add a card to get started.' : 'No cards on this board.'}</p>
      {/each}
      {#if landing}<div class="landing" data-glide="landing" style:grid-area={area(landing)}><div class="sheet"></div></div>{/if}
    </div>
  {/if}
  {#if boards.warning && !outlined}<p role="alert" class="card warning">{boards.warning}</p>{/if}
</div>
</div>
{/snippet}

<Pages {cards} {page} />

<style>
  .around { position: relative; height: 100%; overflow: clip }
  .spaced { padding: var(--space) }
  .room { position: relative; height: 100%; container: room / size }
  /* Only where it is more than fits: elsewhere the cards come and go over its edges. */
  .scrolls { overflow: hidden auto }
  .drawn { position: absolute; left: 50%; top: 50%; translate: -50% -50% }
  /* A board is used by finger, whatever else the machine has. */
  .further :global(:is(.row, .field, .copy, .pill)) { min-height: 44px }
  .further :global(:is(.row, .field, .pill)) { font-size: 16px }
  .cards {
    display: grid;
    height: 100%;
    grid-template:
      "waiting waiting" 1.1fr
      "crew    queue"   2.55fr
      "day     day"     1.2fr
      "load    loaded"  1.65fr / 1fr 1fr;
    gap: var(--space);
  }
  .waiting { grid-area: waiting }
  .crew { grid-area: crew }
  .queue { grid-area: queue }
  .day { grid-area: day }
  .load { grid-area: load }
  .loaded { grid-area: loaded }
  .cards.fixed { grid-template: repeat(12, minmax(0, 1fr)) / repeat(12, minmax(0, 1fr)) }
  /* A card in the hand may hang over the edge; the board does not grow by it. */
  .cards:has(> .held) { overflow: clip }
  .cards { isolation: isolate }
  /* The board gives a tile its size, and only the sheet in it moves and grows: that is laid out within the tile alone, and
     not the whole page with it. */
  .tile, .landing { contain: layout size; position: relative }
  .sheet { position: absolute; inset: 0; display: grid; border-radius: var(--radius); transition: box-shadow var(--quick) }
  /* What was let go of stays above the others until it lies. */
  .tile { z-index: 0; transition: z-index 0s var(--travel) }
  .held { z-index: 3; transition: none }
  .held .sheet { box-shadow: 0 8px 24px color-mix(in srgb, var(--shade) 60%, transparent) }
  /* Where it will lie when it is let go. */
  .landing { z-index: -1 }
  .landing .sheet { border: 1px solid var(--line-strong); background: var(--well) }
  .body { overflow: clip; border-radius: inherit }
  .body[inert] :global(.stand > header) { visibility: hidden }
  .body[inert] :global(.content) { opacity: 0.7 }
  .warning {
    position: absolute;
    left: 50%;
    bottom: 18px;
    translate: -50%;
    border-color: var(--ember);
    padding: 12px 16px;
    pointer-events: none;
  }
  .none { padding: 20px }
  .none .row { display: flex; align-items: center; min-height: 44px; padding: 0 12px }
  .empty { grid-area: 1 / 1 / -1 / -1; place-self: center }
  .tile, .sheet, .body {
    display: grid;
    min-width: 0;
    min-height: 0;
    overflow-wrap: anywhere;
  }
  .cards :global(.stand) {
    padding: clamp(12px, 2.4cqmin, 24px);
    font-size: clamp(16px, 1.4cqmax, 21px);
    line-height: 1.32;
  }
  .cards :global(.stand > header) { margin-bottom: 10px }
  .cards :global(h2) {
    font-size: clamp(19px, 4.2cqi, 26px);
    letter-spacing: -0.015em;
  }
  .cards :global(.hold + .hold) { border-top: 1px solid var(--line) }
  .cards :global(.hold > .row) { min-height: 48px; padding-right: 54px !important }
  .cards :global(.hold > .copy) {
    min-width: 44px;
    height: 44px;
    background: none;
  }
  .cards :global(.hold > .copy:hover) { background: var(--raised) }
  .cards :global(.task) { padding-block: 8px; contain-intrinsic-height: auto 48px }
  .cards :global(.task .title) { --n: 5 }
  .cards :global(.task > i) { font-size: max(14px, 0.8em) }
  .cards :global(.task > svg), .cards :global(.task > i) { align-self: center; margin-top: 0 }
  @container card (max-height: 540px) and (max-width: 535px) {
    .cards :global(.content) { font-size: 16px }
    .cards :global(.task) { padding-block: 4px }
    .cards :global(.hold > .row) { min-height: 44px }
  }
  @container room (min-aspect-ratio: 2 / 1) {
    .cards {
      grid-template:
        "waiting crew queue load"   0.9fr
        "day     crew queue load"   0.25fr
        "day     crew queue loaded" 0.85fr / 1.08fr 1fr 1fr 1.04fr;
    }
  }
  @container room (min-aspect-ratio: 1 / 1) and (aspect-ratio < 2 / 1) {
    .cards {
      grid-template:
        "waiting crew crew   queue"  1fr
        "day     crew crew   queue"  1fr
        "load    load loaded loaded" 1.1fr / 4fr 3fr 1fr 4fr;
    }
  }
  .scrolls .cards { min-height: var(--narrow) }
  .scrolls .cards:not(.fixed) {
    grid-template:
      "waiting" 1fr
      "crew"    1.5fr
      "queue"   1.5fr
      "day"     1fr
      "load"    1.6fr
      "loaded"  1.2fr / 1fr;
  }
</style>
