<script lang="ts">
  // The bar of a board in its own window: out of sight, until one draws it down from the upper edge. It lies over the cards,
  // follows the finger or the mouse, and goes with a stroke up, a tap beside it, or by itself when nobody uses it. Details that
  // are open go when it comes. While it is there, Praetorium's own window is moved by it and gets another size.
  import type { Snippet } from 'svelte'
  import { route } from '../lib/route.svelte.ts'
  let { children }: { children: Snippet } = $props()
  /** How near to the edge a stroke begins: above what stands in a card. */
  const EDGE = 24
  /** Less is a tap that was not quite still. */
  const STILL = 8
  /** As long as Windows and browsers take a finger for one that is held still. */
  const LONG = 500
  /** So long it stays when nobody uses it. */
  const REST = 10_000
  let shown = $state(false)
  let height = $state(0)
  /** How far it is out while it is drawn. */
  let out = $state<number | null>(null)
  let held: { id: number; x: number; y: number; from: number; empty: boolean } | null = null
  let drawn = false
  /** Praetorium's own window goes along with the mouse or with the finger that is down, or only the edges named do. */
  const { praetoriumMove: along, praetoriumHold: hold } = window as { praetoriumMove?: () => void; praetoriumHold?: (edges: string) => void }
  /** What of the window is held: its edges by name, all of them when it moves. */
  let taken = $state('')
  let long: ReturnType<typeof setTimeout> | undefined
  let bar = $state<HTMLElement>()

  let rest: ReturnType<typeof setTimeout> | undefined
  const opened = () => document.querySelector('dialog[open], :popover-open')
  /** It was used: from here on it stays for a while. What is still in use says so by itself when it ends. */
  function used() {
    clearTimeout(rest)
    if (shown && !held && !taken && !opened()) rest = setTimeout(() => (shown = false), REST)
  }
  $effect(() => {
    void shown
    used()
    return () => clearTimeout(rest)
  })

  // It goes when one goes elsewhere or opens something. That something closes is no reason: the bar does it itself.
  const view = $derived(route.view)
  $effect(() => {
    void view
    shown = false
  })
  $effect(() => {
    if (route.way.length) shown = false
  })
  /** It is out, and what was open over the cards makes room for it. */
  function comes() {
    shown = true
    route.back(0)
  }
  type Finger = Pick<PointerEvent, 'pointerId' | 'pointerType' | 'button' | 'isPrimary' | 'clientX' | 'clientY' | 'type'> & { target: EventTarget | null }
  function down(event: Finger) {
    drawn = false
    clearTimeout(long)
    if (event.button || !event.isPrimary || opened()) return
    const at = event.target as Element
    const empty = shown && !!at.closest('.drawer') && !at.closest('a, button, input, select')
    if (shown || event.clientY <= EDGE) held = { id: event.pointerId, x: event.clientX, y: event.clientY, from: shown ? height : 0, empty: empty && event.pointerType === 'mouse' }
    if (hold && event.pointerType === 'touch' && (empty || at.closest('.beside'))) {
      const edges = empty ? '' : near(event.clientX, event.clientY)
      if (edges !== null) long = setTimeout(() => take(edges), LONG)
    }
    used()
  }
  /** The edges in whose third of the window a place is, or null in the middle of it. */
  function near(x: number, y: number) {
    const side = (at: number, whole: number, first: string, last: string) => (at < whole / 3 ? first : at > (whole * 2) / 3 ? last : '')
    return [side(x, innerWidth, 'left', 'right'), side(y, innerHeight, 'top', 'bottom')].filter(Boolean).join(' ') || null
  }
  /** The finger was still for long enough. From here on the window follows it, and here it counts no more. */
  function take(edges: string) {
    held = out = null
    drawn = true
    taken = edges || 'left top right bottom'
    used()
    hold!(edges)
  }
  function letGo() {
    taken = ''
    used()
  }
  function move(event: Finger) {
    if (event.pointerId !== held?.id) return
    const [dx, dy] = [event.clientX - held.x, event.clientY - held.y]
    if (out === null) {
      if (Math.hypot(dx, dy) < STILL) return
      clearTimeout(long)
      if (along && held.empty) {
        held = null
        drawn = true
        taken = 'left top right bottom'
        used()
        return along()
      }
      // Only down when it is hidden, and up when it is there.
      if (Math.abs(dx) > Math.abs(dy) || dy > 0 === shown) {
        held = null
        return used()
      }
      drawn = true
    }
    out = Math.min(height, Math.max(0, held.from + dy))
  }
  function up(event: Finger) {
    if (event.pointerId !== held?.id) return
    clearTimeout(long)
    if (out !== null && event.type === 'pointerup') {
      if (shown) shown = out > height * 0.7
      else if (out > height * 0.3) comes()
    }
    held = out = null
    used()
  }
  /** A finger near the upper edge of the screen that Windows keeps to itself: the page hears of it only here, and as a touch only
      once it is lifted without having moved. One that is a touch by now counts as that. */
  function kept(event: Event) {
    const [kind, x, y] = (event as CustomEvent<[string, number, number]>).detail
    const [clientX, clientY] = [x / devicePixelRatio, y / devicePixelRatio]
    const finger = { pointerId: -1, pointerType: 'touch', button: 0, isPrimary: true, clientX, clientY, type: 'pointer' + kind, target: document.elementFromPoint(clientX, clientY) }
    if (kind === 'down') {
      if (shown && !held && bar!.contains(finger.target)) down(finger)
    } else if (kind === 'move') move(finger)
    else up(finger)
  }
  /** Windows keeps a finger's stroke from the edge of the screen. Praetorium's own window hears of it all the same. */
  function told() {
    if (!opened()) comes()
  }
  $effect(() => {
    const all = { praetoriumbar: told, praetoriumkept: kept, praetoriumlet: letGo }
    for (const [name, does] of Object.entries(all)) addEventListener(name, does)
    return () => {
      clearTimeout(long)
      for (const [name, does] of Object.entries(all)) removeEventListener(name, does)
    }
  })
  const using = (event: Event) => bar?.contains(event.target as Node) && used()
  /** What was drawn is not clicked as well. */
  function click(event: MouseEvent) {
    if (!drawn) return
    drawn = false
    event.stopPropagation()
    event.preventDefault()
  }
  /** Neither marks text nor takes a link along. */
  const mouse = (event: MouseEvent) => held && event.preventDefault()
  /** Without this the browser takes the stroke for scrolling. */
  function touches(element: HTMLElement) {
    const { ownerDocument: page } = element
    const stay = (event: TouchEvent) => held && event.cancelable && (event.touches[0].clientY > held.y) !== shown && event.preventDefault()
    page.addEventListener('touchmove', stay, { passive: false })
    return () => page.removeEventListener('touchmove', stay)
  }
</script>

<svelte:window onpointerdowncapture={down} onpointermove={move} onpointerup={up} onpointercancel={up} onmousedowncapture={mouse} onclickcapture={click} />
<svelte:document onpointermovecapture={using} onpointerupcapture={using} onkeydowncapture={using} ontogglecapture={used} onclosecapture={used} />

{#if shown}<div class="beside" role="presentation" onclick={() => (shown = false)}></div>{/if}
<div class={['drawer', { drawn: out !== null }]} inert={!shown} bind:this={bar} bind:offsetHeight={height} style:translate="0 {out === null ? (shown ? '0' : '-100%') : `${out - height}px`}" {@attach touches}>
  {@render children()}
</div>
{#if taken}<i class={['frame', taken]}></i>{/if}

<style>
  .beside { position: fixed; z-index: 5; inset: 0; touch-action: none }
  .drawer {
    position: fixed;
    z-index: 6;
    inset: 0 0 auto;
    padding: 4px 14px;
    border-bottom: 1px solid var(--line-strong);
    background: var(--ground);
    touch-action: none;
    transition: translate var(--quick) var(--ease);
  }
  .drawn { transition: none }
  /* What of the window goes along with the finger. */
  .frame { position: fixed; z-index: 7; inset: 0; border: 0 solid var(--ember); pointer-events: none }
  .left { border-left-width: 4px }
  .top { border-top-width: 4px }
  .right { border-right-width: 4px }
  .bottom { border-bottom-width: 4px }
</style>
