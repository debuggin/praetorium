// Naming things to an agent: one is copied by its glyph or the key c, several are chosen first with Ctrl and Shift.
import { group } from './reference.ts'

export type Pick = { thing: string; line: () => string }

const held = new WeakMap<Element, Pick>()
/** Every row and card that stands for something is a hold: it knows its thing and how that is written. */
export const holds = (pick: Pick) => (element: Element) => void held.set(element, pick)
export const heldBy = (element: Element | null | undefined) => {
  const hold = element?.closest('.hold')
  return hold ? held.get(hold) : undefined
}

class Picks {
  all = $state.raw<Pick[]>([])
  has = $derived(new Set(this.all.map((pick) => pick.thing)))
  #last: string | null = null

  turn(pick: Pick) {
    this.#last = pick.thing
    this.all = this.has.has(pick.thing) ? this.all.filter((one) => one.thing !== pick.thing) : [...this.all, pick]
  }
  /** Takes a row that was clicked; `through` takes all from the last one chosen to it. */
  take(element: Element, through: boolean) {
    const own = heldBy(element)
    if (!own) return
    const row = element.closest('.hold')!
    const list = [...(row.closest('.scroll, .rows') ?? document).querySelectorAll('.hold')].map((one) => held.get(one)!)
    const from = list.findIndex((pick) => pick.thing === this.#last)
    if (!through || from < 0) return this.turn(own)
    const to = list.indexOf(own)
    const part = list.slice(Math.min(from, to), Math.max(from, to) + 1)
    this.all = [...this.all, ...part.filter((pick) => !this.has.has(pick.thing))]
    this.#last = own.thing
  }
  clear() {
    this.all = []
  }
}
export const picks = new Picks()

/** The thing in the panel, for the key c. */
export const here = $state<{ line: (() => string) | null }>({ line: null })
/** What was copied last, said for a moment. */
export const copied = $state({ text: '', wrong: '' })
let timer = 0

/** A browser gives a page the clipboard only from this machine or over https, and not within a frame of another site. There
    the page copies as one does by hand. */
function byHand(text: string) {
  const field = Object.assign(document.createElement('textarea'), { value: text, readOnly: true })
  field.style.cssText = 'position: fixed; top: 0; opacity: 0'
  const held = document.activeElement
  // While a dialog is open only what stands in it can be selected.
  ;(document.querySelector('dialog[open]') ?? document.body).append(field)
  field.select()
  const done = document.execCommand('copy')
  field.remove()
  if (held instanceof HTMLElement) held.focus({ preventScroll: true })
  if (!done) throw new Error('the browser refused')
}

/** Puts a text on the clipboard; one that has yet to be fetched may be promised. */
export async function copy(text: string | Promise<string>) {
  clearTimeout(timer)
  try {
    const whole = Promise.resolve(text)
    if (!navigator.clipboard) byHand(await whole)
    else {
      const item = new ClipboardItem({ 'text/plain': whole.then((text) => new Blob([text], { type: 'text/plain' })) })
      await navigator.clipboard.write([item]).catch(async () => byHand(await whole))
    }
    Object.assign(copied, { text: (await whole).split('\n')[0], wrong: '' })
  } catch (e) {
    Object.assign(copied, { text: '', wrong: `It could not be copied: ${(e as Error).message}` })
  }
  timer = window.setTimeout(() => Object.assign(copied, { text: '', wrong: '' }), 2600)
  return !copied.wrong
}

/** Several lines as one text, named by what they are. */
export const together = (lines: string[], says?: string) => {
  const all = (start: string) => lines.every((line) => line.startsWith(start))
  return group(says ?? (all('pensum:') ? 'items' : all('tabula:') ? 'memories' : 'things'), lines)
}
