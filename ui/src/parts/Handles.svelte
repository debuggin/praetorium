<script lang="ts">
  import { boards, type Card } from '../lib/boards.svelte.ts'
  import { place, shift } from '../lib/grid.ts'
  import { label } from '../lib/pins.ts'
  import Icon from './Icon.svelte'
  let { card, width, height }: { card: Card; width: number; height: number } = $props()
  const name = $derived(label(card.source))

  function key(event: KeyboardEvent, resize: boolean) {
    const delta = { ArrowRight: [1,0], ArrowDown: [0,1], ArrowLeft: [-1,0], ArrowUp: [0,-1] }[event.key]
    if (!delta) return
    event.preventDefault()
    boards.change(place(boards.cards, shift(card, delta[0], delta[1], resize, boards.shape), boards.shape))
  }

  /** Recompute from where this gesture began. Passing over a neighbour must not leave it smaller. */
  function drag(event: PointerEvent, resize: boolean) {
    if (event.button || !event.isPrimary) return
    const handle = event.currentTarget as HTMLButtonElement
    handle.setPointerCapture(event.pointerId)
    const start = card
    const before = boards.cards
    let x = 0, y = 0
    handle.onpointermove = (e) => {
      const dx = Math.round(12 * (e.clientX - event.clientX) / (width + 12))
      const dy = Math.round(12 * (e.clientY - event.clientY) / (height + 12))
      if (x === dx && y === dy) return
      x = dx
      y = dy
      boards.change(place(before, shift(start, x, y, resize, boards.shape), boards.shape))
    }
    handle.onpointercancel = () => boards.change(before)
    handle.onlostpointercapture = () => {
      handle.onpointermove = handle.onpointercancel = handle.onlostpointercapture = null
    }
  }
</script>

<button class="move" aria-label="Move {name}" data-tip="Move with the arrow keys or drag"
  onkeydown={(e) => key(e, false)} onpointerdown={(e) => drag(e, false)}><Icon name="move" size={20} /><span class="cut">{name}</span></button>
<button class="off" aria-label="Take off {name}" data-tip="Take off" onclick={() => boards.change(boards.cards.filter((c) => c !== card))}><Icon name="close" size={20} /></button>
<button class="resize" aria-label="Resize {name}" data-tip="Resize with the arrow keys or drag"
  onkeydown={(e) => key(e, true)} onpointerdown={(e) => drag(e, true)}><Icon name="resize" size={20} /></button>

<style>
  button {
    position: absolute;
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 44px;
    height: 44px;
    border-radius: var(--radius-in);
    background: var(--raised);
    color: var(--ink-2);
    touch-action: none;
    user-select: none !important;
  }
  button:hover { color: var(--ink) }
  .move { top: 8px; left: 8px; right: 58px; justify-content: start; gap: 12px; padding: 0 12px; cursor: grab; color: var(--ink) }
  .move:active { cursor: grabbing }
  .move :global(svg) { flex: none; color: var(--ember) }
  .off { top: 8px; right: 8px }
  .resize { right: 8px; bottom: 8px; cursor: nwse-resize; color: var(--ember); border: 1px solid var(--line-strong) }
</style>
