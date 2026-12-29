// Which text the one tooltip shows, and beside what. parts/Tip.svelte draws it.
import { boxOf, type Box } from './move.ts'

const FIRST = 350
export const TOUCH = 450
/** Text that may be cut: on one line, after some lines, or in the middle. */
const CUT = '.cut, .lines, .middle'

const isCut = (element: Element) => {
  const part = element.matches('.middle') ? element.querySelector('.cut')! : element
  return part.scrollWidth > part.clientWidth + 1 || part.scrollHeight > part.clientHeight + 3
}
const textOf = (element: Element) => (element.textContent ?? '').trim()

/** What an element has to say beyond what is seen of it; with `whole` also what stands in it, and by a finger, which cannot
    point at one of its small parts, what each of them says. */
function about(target: Element, whole: boolean, finger: boolean) {
  const near = target.closest(CUT)
  // The parts of a text that is cut in its middle are one text.
  const cut = near?.closest('.middle') ?? near
  const all = whole ? [target, ...target.querySelectorAll(CUT)].filter((one) => one.matches(CUT) && !one.parentElement?.closest('.middle')) : cut ? [cut] : []
  const noted = target.closest<HTMLElement>('[data-tip]')
  const parts = finger ? [...target.querySelectorAll<HTMLElement>('[data-tip]')].filter((one) => one.checkVisibility()) : []
  const says = [...all.filter(isCut).map(textOf), noted?.dataset.tip ?? '', ...parts.map((one) => one.dataset.tip!)]
  const text = [...new Set(says.filter(Boolean))].join('\n')
  return text ? { text, shortcut: finger ? undefined : noted?.dataset.shortcut, by: whole ? target : cut && isCut(cut) ? cut : noted! } : null
}

class Tip {
  text = $state('')
  shortcut = $state('')
  box = $state.raw<Box | null>(null)
  #timer = 0
  #on: Element | null = null
  #last = 0
  /** Shown by a finger that is still there: lifting it is no tap. */
  #touched = false

  /** What it speaks of can go without the hand doing anything, as by the way back or by what agents do. It goes with it. */
  #watch = new MutationObserver(() => this.#of?.checkVisibility() || this.gone())
  #of: Element | null = null

  /** Shows a text beside a place in `of`, such as something that is drawn there and has no element of its own. */
  show(text: string, box: Box, of: Element, shortcut = '') {
    this.text = text
    this.shortcut = shortcut
    this.box = box
    this.#of = of
    this.#watch.observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'style', 'hidden', 'open'] })
  }
  gone = () => {
    clearTimeout(this.#timer)
    this.#watch.disconnect()
    this.#of = null
    if (this.box) this.#last = performance.now()
    this.#on = this.box = null
  }
  #beside(target: Element, whole = false, finger = false) {
    const found = target.isConnected && about(target, whole, finger)
    if (!found) return
    // It stands below the whole row, so that it covers none of it.
    const [own, row] = [boxOf(found.by), boxOf(found.by.closest('.row, button, a') ?? found.by)]
    this.#on = found.by
    this.show(found.text, { ...row, x: own.x }, found.by, found.shortcut)
  }
  over = (event: PointerEvent) => {
    const target = event.target as Element
    // Who drags over text wants to see it.
    if (event.pointerType === 'touch' || event.buttons || target.matches('canvas') || this.#on?.contains(target)) return
    this.gone()
    if (!target.closest(`${CUT}, [data-tip]`)) return
    // Going on from one to the next one needs no second wait.
    this.#timer = window.setTimeout(() => this.#beside(target), performance.now() - this.#last < 300 ? 60 : FIRST)
  }
  down = (event: PointerEvent) => {
    this.gone()
    this.#touched = false
    if (event.pointerType !== 'touch') return
    const target = event.target as Element
    // A finger is not as exact as a pointer: what it is on is the row.
    const row = target.closest('.row, button, a')
    this.#timer = window.setTimeout(() => {
      this.#beside(row ?? target, !!row, !!row)
      this.#touched = !!this.box
    }, TOUCH)
  }
  move = (event: PointerEvent) => {
    if (event.pointerType === 'touch' && Math.hypot(event.movementX, event.movementY) > 6) this.gone()
  }
  up = (event: PointerEvent) => {
    if (event.pointerType === 'touch' && !this.box) clearTimeout(this.#timer)
  }
  /** The menu a browser has for a link would lie over the text, and the tap would open the link. */
  instead = (event: Event) => {
    if (!this.#touched) return
    event.preventDefault()
    event.stopPropagation()
    if (event.type === 'click') this.#touched = false
  }
  focus = (event: FocusEvent) => {
    const target = event.target as Element
    if (target.matches(':focus-visible')) this.#timer = window.setTimeout(() => this.#beside(target, true), FIRST)
  }
}
export const tip = new Tip()
