// Which text the one tooltip shows, and beside what. parts/Tip.svelte draws it.
import { boxOf, type Box } from './move.ts'

const FIRST = 350
const TOUCH = 450
/** Text that may be cut: on one line, after some lines, or in the middle. */
const CUT = '.cut, .lines, .middle'

const isCut = (element: Element) => {
  const part = element.matches('.middle') ? element.querySelector('.cut')! : element
  return part.scrollWidth > part.clientWidth + 1 || part.scrollHeight > part.clientHeight + 3
}
const textOf = (element: Element) => (element.textContent ?? '').trim()

/** What an element has to say beyond what is seen of it; with `whole` also what stands in it. */
function about(target: Element, whole: boolean) {
  const near = target.closest(CUT)
  // The parts of a text that is cut in its middle are one text.
  const cut = near?.closest('.middle') ?? near
  const all = whole ? [target, ...target.querySelectorAll(CUT)].filter((one) => one.matches(CUT) && !one.parentElement?.closest('.middle')) : cut ? [cut] : []
  const noted = target.closest<HTMLElement>('[data-tip]')
  const says = [...all.filter(isCut).map(textOf), noted?.dataset.tip ?? '']
  const text = [...new Set(says.filter(Boolean))].join('\n')
  return text ? { text, by: whole ? target : cut && isCut(cut) ? cut : noted! } : null
}

class Tip {
  text = $state('')
  box = $state.raw<Box | null>(null)
  #timer = 0
  #on: Element | null = null
  #last = 0

  /** Shows a text beside something that is drawn and has no element of its own. */
  show(text: string, box: Box) {
    this.text = text
    this.box = box
  }
  gone = () => {
    clearTimeout(this.#timer)
    if (this.box) this.#last = performance.now()
    this.#on = this.box = null
  }
  #beside(target: Element, whole = false) {
    const found = target.isConnected && about(target, whole)
    if (!found) return
    // It stands below the whole row, so that it covers none of it.
    const [own, row] = [boxOf(found.by), boxOf(found.by.closest('.row, button, a') ?? found.by)]
    this.#on = found.by
    this.show(found.text, { ...row, x: own.x })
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
    if (event.pointerType === 'touch') this.#timer = window.setTimeout(() => this.#beside(event.target as Element), TOUCH)
  }
  move = (event: PointerEvent) => {
    if (event.pointerType === 'touch' && Math.hypot(event.movementX, event.movementY) > 6) this.gone()
  }
  up = (event: PointerEvent) => {
    if (event.pointerType === 'touch' && !this.box) clearTimeout(this.#timer)
  }
  focus = (event: FocusEvent) => {
    const target = event.target as Element
    if (target.matches(':focus-visible')) this.#timer = window.setTimeout(() => this.#beside(target, true), FIRST)
  }
}
export const tip = new Tip()
