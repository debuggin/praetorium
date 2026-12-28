// Any text can be selected with the mouse, also where a click on it does something. No browser lets one begin a
// selection in a link, it drags the address instead; so while the mouse is down on a link, it is none.
let from = [0, 0]
let held: { link: HTMLAnchorElement; href: string } | null = null
/** How far a hand may slip in a click. */
const SLIP = 3

export function press(event: PointerEvent) {
  release()
  from = [event.clientX, event.clientY]
  const link = (event.target as Element).closest('a')
  const href = link?.getAttribute('href')
  if (!link || !href || event.button || event.pointerType === 'touch' || link.matches('.pill')) return
  held = { link, href }
  link.removeAttribute('href')
}

/** Comes before the click, which finds the link as it was, with the keyboard on it. */
export function release() {
  if (!held) return
  const { link, href } = held
  held = null
  // It may lead elsewhere by now.
  if (!link.hasAttribute('href')) link.setAttribute('href', href)
  link.focus({ preventScroll: true })
}

/** A caret stands between two letters: which of them the pointer is on. */
function letterAt(node: Text, offset: number, x: number) {
  if (!offset) return 0
  const range = document.createRange()
  range.setStart(node, offset - 1)
  range.setEnd(node, offset)
  return range.getBoundingClientRect().right > x ? offset - 1 : offset
}
/** The letter that the first of several clicks met. */
let met: { node: Text; at: number } | null = null
let swallow = false

export function down(event: MouseEvent) {
  const target = event.target as Element
  swallow = false
  // Shift with a click chooses rows up to there, so it does not stretch the selection too.
  if (event.shiftKey && target.closest('.hold > a')) return event.preventDefault()
  if (event.button) return
  if (event.detail < 2) {
    const row = target.closest('a, button.row')
    // A press on text that is selected would let go of it only at the end of the click, with what two clicks took since.
    if (row) getSelection()!.removeAllRanges()
    const caret = row && document.caretPositionFromPoint?.(event.clientX, event.clientY)
    met = caret && caret.offsetNode instanceof Text ? { node: caret.offsetNode, at: letterAt(caret.offsetNode, caret.offset, event.clientX) } : null
  } else if (met && !target.contains(met.node)) {
    // The first click opened something, and that stands under the pointer now. What was meant is the text from before,
    // which is gone when one went on within the panel.
    event.preventDefault()
    if (!met.node.isConnected) return
    swallow = true
    const { node, at } = met
    if (event.detail > 2) return getSelection()!.selectAllChildren(node.parentElement!)
    const word = new Intl.Segmenter(undefined, { granularity: 'word' }).segment(node.data).containing(Math.min(at, node.length - 1))
    if (word) getSelection()!.setBaseAndExtent(node, word.index, node, word.index + word.segment.length)
  }
}

export const isSelecting = () => !getSelection()!.isCollapsed

/** The click that ends a drag over text is none, nor is a further one that was meant for a text. It has to be asked for before anything else hears of the click. */
export function letGo(event: MouseEvent) {
  const byMouse = event.isTrusted && event.detail > 0
  const dragged = Math.hypot(event.clientX - from[0], event.clientY - from[1]) > SLIP && isSelecting()
  if (!byMouse || !(dragged || swallow)) return
  event.preventDefault()
  event.stopPropagation()
}
