<script lang="ts">
  import { boards, type Card } from '../lib/boards.svelte.ts'
  import { boxOf } from '../lib/move.ts'
  import { label } from '../lib/pins.ts'
  import Icon from './Icon.svelte'
  let { card, width, height }: { card: Card; width: number; height: number } = $props()
  const name = $derived(label(card.source))
  /** A twelfth of the board with the gap beside it. */
  const unit = $derived<[number, number]>([(width + 12) / 12, (height + 12) / 12])

  function key(event: KeyboardEvent, corner: boolean) {
    const by = { ArrowRight: [1, 0], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowUp: [0, -1] }[event.key] as [number, number] | undefined
    if (!by) return
    event.preventDefault()
    boards.step(card.source, corner, by, unit)
  }

  function drag(event: PointerEvent, corner: boolean) {
    if (event.button || !event.isPrimary || boards.grip) return
    const handle = event.currentTarget as HTMLButtonElement
    const board = handle.closest<HTMLElement>('.cards')!
    const room = board.parentElement!
    const { source } = card
    /** Where the pointer is on the board, which can scroll below it. */
    const on = ({ clientX, clientY }: PointerEvent) => {
      const { x, y } = boxOf(board)
      return [clientX - x, clientY - y]
    }
    const [seen, place] = [boxOf(handle.closest('.sheet')!), boxOf(handle.closest('.tile')!)]
    const box = { ...seen, x: seen.x - place.x, y: seen.y - place.y }
    const start = on(event)
    let last = event
    const stop = new AbortController()
    const heard = { signal: stop.signal }
    function move(e = last) {
      if (e.pointerId !== event.pointerId) return
      last = e
      const at = on(e)
      const [dx, dy] = [at[0] - start[0], at[1] - start[1]]
      const now = corner ? { ...box, w: Math.max(0, box.w + dx), h: Math.max(0, box.h + dy) } : { ...box, x: box.x + dx, y: box.y + dy }
      const by = corner ? [dx, dy] : [now.x, now.y]
      boards.carry(now, { by: [by[0] / unit[0], by[1] / unit[1]], at: [(at[0] + 6) / unit[0], (at[1] + 6) / unit[1]], unit })
    }
    boards.take(source, corner, box)
    handle.setPointerCapture(event.pointerId)
    handle.addEventListener('pointermove', move, heard)
    room.addEventListener('scroll', () => move(), heard)
    handle.addEventListener('pointerup', (e) => { if (e.pointerId === event.pointerId) boards.drop() }, heard)
    // Also the end of every drag. One that was not let go of on purpose changes nothing.
    handle.addEventListener('lostpointercapture', () => {
      stop.abort()
      if (boards.grip?.source === source) boards.letGo()
    }, heard)
  }
</script>

<button class="move" aria-label="Move {name}" data-tip="Move with the arrow keys or drag"
  onkeydown={(e) => key(e, false)} onblur={() => (boards.keyed = null)} onpointerdown={(e) => drag(e, false)}><Icon name="move" size={20} /><span class="cut">{name}</span></button>
<button class="off" aria-label="Take off {name}" data-tip="Take off" onclick={() => boards.change(boards.cards.filter((c) => c.source !== card.source))}><Icon name="close" size={20} /></button>
<button class="resize" aria-label="Resize {name}" data-tip="Resize with the arrow keys or drag"
  onkeydown={(e) => key(e, true)} onblur={() => (boards.keyed = null)} onpointerdown={(e) => drag(e, true)}><Icon name="resize" size={20} /></button>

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
