<script lang="ts">
  // The cards of a board and the pages beside them, in one row of which one sees one. A finger that goes sideways takes the row
  // along; the dots at the lower edge say where one is, and lead there. A board without further pages is its cards alone.
  import { untrack, type Snippet } from 'svelte'
  import { boards } from '../lib/boards.svelte.ts'
  import { plugins } from '../lib/plugins.svelte.ts'
  let { cards, page }: { cards: Snippet; page: Snippet<[source: string, n: number]> } = $props()
  /** Less is a tap that was not quite still. */
  const STILL = 8
  /** Let go here, or with a stroke that would come so far within the time of a glide, it goes on; as with the bar above (Drawer). */
  const FAR = 0.3
  const AHEAD = 320
  /** How far the row is from its place while a finger has it. */
  let off = $state<number | null>(null)
  /** The first time it stands where the address says, and does not come there. */
  let stands = $state(!boards.ready)
  $effect(() => {
    if (stands && boards.ready) requestAnimationFrame(() => (stands = false))
  })
  const last = $derived(boards.pages.length)
  const turns = $derived(last > 0 && !boards.draft)

  // However something was chosen on a page, it is so again when one comes back, also another day.
  $effect(() => {
    const page = boards.pages[boards.at - 1]
    if (!page) return
    const words = boards.words(page)
    untrack(() => boards.keep(page, words))
  })

  /** Whether something between a place and the row takes a finger sideways itself: it scrolls so, or its style says so. */
  function taken(at: Element | null, row: Element) {
    for (; at && at !== row; at = at.parentElement) {
      const { overflowX, touchAction } = getComputedStyle(at)
      if (at.scrollWidth > at.clientWidth && /auto|scroll/.test(overflowX)) return true
      if (!/auto|manipulation|pan-x/.test(touchAction)) return true
    }
    return false
  }
  /** The first direction of the finger decides, as it does for the bar: down or up, and it is the browser's. */
  function swipes(row: HTMLElement) {
    let stop: AbortController | null = null
    function down(event: TouchEvent) {
      // A second finger ends it, and the row goes back.
      const second = !!stop
      stop?.abort()
      stop = off = boards.toward = null
      if (second || event.touches.length > 1) return
      const target = event.target as HTMLElement
      const { clientX: x, clientY: y } = event.touches[0]
      const from = boards.at
      const width = row.clientWidth
      const own = taken(target, row)
      /** Where the finger was, and when, to know how fast it goes at the end. */
      const way: [number, number][] = [[event.timeStamp, 0]]
      const heard = (stop = new AbortController())
      const end = () => {
        heard.abort()
        stop = off = boards.toward = null
      }
      function move(event: TouchEvent) {
        const [dx, dy] = [event.touches[0].clientX - x, event.touches[0].clientY - y]
        if (off === null) {
          if (Math.hypot(dx, dy) < STILL) return
          if (Math.abs(dx) <= Math.abs(dy) || !event.cancelable || !(dx < 0 ? from < last : from > 0) || own) return end()
        }
        event.preventDefault()
        off = Math.max(from < last ? -width : 0, Math.min(from > 0 ? width : 0, dx))
        boards.toward = off ? from - Math.sign(off) : null
        way.push([event.timeStamp, off])
      }
      function up(event: TouchEvent) {
        // Counted over the last tenth of a second; a finger that rests has no speed.
        const [at, was] = way.findLast(([at]) => event.timeStamp - at >= 100) ?? way[0]
        const far = off === null || event.type !== 'touchend' ? 0 : (off + ((off - was) / (event.timeStamp - at)) * AHEAD) / width
        const to = far < -FAR && from < last ? from + 1 : far > FAR && from > 0 ? from - 1 : from
        end()
        if (to !== from) boards.turn(to)
      }
      // What was touched hears of its finger to the end, also when news has taken it off the page by then.
      const how = { signal: heard.signal, passive: false }
      target.addEventListener('touchmove', move, how)
      for (const name of ['touchend', 'touchcancel'] as const) target.addEventListener(name, up, how)
    }
    row.addEventListener('touchstart', down, { passive: false })
    return () => {
      row.removeEventListener('touchstart', down)
      stop?.abort()
      stop = off = boards.toward = null
    }
  }
</script>

<div class="pages" {@attach turns && swipes}>
  <div class={['row-of', { moves: off === null && !stands }]} style:translate={last && (boards.at || off !== null || !stands) ? `calc(${-100 * boards.at}% + ${off ?? 0}px)` : undefined}>
    <div class="one" inert={boards.at !== 0}>{@render cards()}</div>
    {#each boards.pages as source, n (source)}
      <div class="one" style:left="{100 * (n + 1)}%" inert={boards.at !== n + 1} data-page={source}>{@render page(source, n + 1)}</div>
    {/each}
  </div>
  {#if turns}
    <nav class="dots" aria-label="Pages of the board">
      {#each ['Cards', ...boards.pages.map((source) => plugins.title(source, 'pages'))] as name, n (n)}
        <button aria-label={name} aria-current={n === boards.at ? 'page' : undefined} data-tip={name} onclick={() => n !== boards.at && boards.turn(n)}></button>
      {/each}
    </nav>
  {/if}
</div>

<style>
  .pages { position: relative; height: 100%; overflow: clip }
  .row-of { height: 100% }
  .moves { transition: translate var(--travel) var(--ease) }
  .one { height: 100% }
  .one[data-page] { position: absolute; top: 0; width: 100% }
  /* In the space below the cards, so that they need not give way. What can be hit reaches up to where a card's content ends. */
  .dots { position: absolute; z-index: 2; bottom: 0; left: 50%; display: flex; translate: -50% }
  .dots button { display: grid; place-items: end center; width: 44px; height: 24px }
  .dots button::before { content: ''; width: 8px; height: 8px; margin-bottom: 2px; border-radius: 50%; background: var(--line-strong) }
  .dots button[aria-current]::before { background: var(--ink) }
</style>
