<script lang="ts">
  // The bar of a board in its own window: out of sight, until one draws it down from the upper edge. It lies over the cards,
  // follows the finger or the mouse, and goes with a stroke up or a tap beside it. Details that are open go when it comes.
  import type { Snippet } from 'svelte'
  import { route } from '../lib/route.svelte.ts'
  let { children }: { children: Snippet } = $props()
  /** How near to the edge a stroke begins: above what stands in a card. */
  const EDGE = 24
  /** Less is a tap that was not quite still. */
  const STILL = 8
  let shown = $state(false)
  let height = $state(0)
  /** How far it is out while it is drawn. */
  let out = $state<number | null>(null)
  let held: { id: number; x: number; y: number; from: number; empty: boolean } | null = null
  let drawn = false
  /** Praetorium's own window goes along with the mouse, held at an empty place of the bar. */
  const along = (window as { praetoriumMove?: () => void }).praetoriumMove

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
  function down(event: PointerEvent) {
    drawn = false
    if (event.button || !event.isPrimary || document.querySelector('dialog[open], :popover-open')) return
    const at = event.target as Element
    const empty = shown && event.pointerType === 'mouse' && !!at.closest('.drawer') && !at.closest('a, button, input, select')
    if (shown || event.clientY <= EDGE) held = { id: event.pointerId, x: event.clientX, y: event.clientY, from: shown ? height : 0, empty }
  }
  function move(event: PointerEvent) {
    if (event.pointerId !== held?.id) return
    const [dx, dy] = [event.clientX - held.x, event.clientY - held.y]
    if (out === null) {
      if (Math.hypot(dx, dy) < STILL) return
      if (along && held.empty) {
        held = null
        drawn = true
        return along()
      }
      // Only down when it is hidden, and up when it is there.
      if (Math.abs(dx) > Math.abs(dy) || dy > 0 === shown) return void (held = null)
      drawn = true
    }
    out = Math.min(height, Math.max(0, held.from + dy))
  }
  function up(event: PointerEvent) {
    if (event.pointerId !== held?.id) return
    if (out !== null && event.type === 'pointerup') {
      if (shown) shown = out > height * 0.7
      else if (out > height * 0.3) comes()
    }
    held = out = null
  }
  /** Windows keeps a finger's stroke from the edge of the screen. Praetorium's own window hears of it all the same. */
  function told() {
    if (!document.querySelector('dialog[open], :popover-open')) comes()
  }
  $effect(() => {
    addEventListener('praetoriumbar', told)
    return () => removeEventListener('praetoriumbar', told)
  })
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

{#if shown}<div class="beside" role="presentation" onclick={() => (shown = false)}></div>{/if}
<div class={['drawer', { drawn: out !== null }]} inert={!shown} bind:offsetHeight={height} style:translate="0 {out === null ? (shown ? '0' : '-100%') : `${out - height}px`}" {@attach touches}>
  {@render children()}
</div>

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
</style>
