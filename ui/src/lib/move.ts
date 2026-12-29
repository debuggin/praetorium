// All movement of the pages. A thing moves only to show where it came from, where it went or what changed; it starts
// from where it stands at that moment, so that any movement can be cut short by the next. Durations and the one easing
// stand in look.css. Only transform and opacity are moved, and the size of a board's cards.
import { flushSync } from 'svelte'

export type Box = { x: number; y: number; w: number; h: number }
export const boxOf = (element: Element): Box => {
  const { x, y, width: w, height: h } = element.getBoundingClientRect()
  return { x, y, w, h }
}

const setting = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim()
/** Milliseconds of a duration in look.css; none when the system asks for less movement. */
export function lasts(name: 'quick' | 'travel') {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return 0
  const value = setting(`--${name}`)
  return Number.parseFloat(value) * (value.endsWith('ms') ? 1 : 1000) || 0
}
let bends: number[] | null = null
/** The easing of look.css, for what is drawn on a canvas or counted. */
export function eased(t: number) {
  bends ??= setting('--ease').match(/[\d.]+/g)?.map(Number) ?? [0.25, 0.8, 0.2, 1]
  if (t <= 0 || t >= 1) return t <= 0 ? 0 : 1
  const [x1, y1, x2, y2] = bends
  const at = (a: number, b: number, u: number) => 3 * a * u * (1 - u) ** 2 + 3 * b * u * u * (1 - u) + u ** 3
  let [low, high] = [0, 1]
  for (let n = 0; n < 24; n++) at(x1, x2, (low + high) / 2) < t ? (low = (low + high) / 2) : (high = (low + high) / 2)
  return at(y1, y2, low)
}
const timing = (name: 'quick' | 'travel'): KeyframeAnimationOptions => ({ duration: lasts(name), easing: setting('--ease') })

const onScreen = ({ x, y, w, h }: Box) => w > 0 && h > 0 && x < innerWidth && y < innerHeight && x + w > 0 && y + h > 0
const running = new WeakMap<Element, Animation>()

/** The same thing may stand in several cards: each moves within its own. */
const places = new WeakMap<Element, number>()
let placed = 0
function nameOf(element: HTMLElement) {
  // A card itself moves within the page that holds it.
  const place = element.parentElement?.closest('.card, .panel') ?? document.body
  if (!places.has(place)) places.set(place, ++placed)
  return `${places.get(place)} ${element.dataset.move}`
}
type Stood = { name: string; box: Box }
/** Where the things that can move stand now, each element with its name in `data-move`. */
function standing() {
  const found = new Map<HTMLElement, Stood>()
  for (const element of document.querySelectorAll<HTMLElement>('[data-move]')) {
    const box = boxOf(element)
    if (onScreen(box)) found.set(element, { name: nameOf(element), box })
  }
  return found
}
/** Where each of those that stand now was before. A movement belongs to one element: its own place counts, whatever else
    shows the same thing. Only one that is new takes the place of one that is gone, if a single one had its name. */
export function origins<T>(before: Map<T, Stood>, now: Map<T, string>) {
  const gone = Map.groupBy([...before].filter(([element]) => !now.has(element)), ([, { name }]) => name)
  const fresh = Map.groupBy([...now].filter(([element]) => !before.has(element)), ([, name]) => name)
  const found = new Map<T, Box>()
  for (const [element, name] of now) {
    const own = before.get(element)
    if (own) own.name === name && found.set(element, own.box)
    else if (gone.get(name)?.length === 1 && fresh.get(name)!.length === 1) found.set(element, gone.get(name)![0][1].box)
  }
  return found
}

let within = false
/** Makes a change to the page, and lets what is there before and after it go from its old place to the new one. */
export function travel(change: () => void) {
  if (within || document.hidden || !lasts('travel')) return change()
  within = true
  try {
    const before = standing()
    flushSync(change)
    const all = [...document.querySelectorAll<HTMLElement>('[data-move]')]
    for (const element of all) running.get(element)?.cancel()
    const was = origins(before, new Map(all.map((element) => [element, nameOf(element)])))
    // How far each has to go; what lies in another that moves is carried by it and goes only the rest of the way.
    const far = new Map(
      all.flatMap((element) => {
        const [old, now] = [was.get(element), boxOf(element)]
        return old && onScreen(now) ? [[element, [old.x - now.x, old.y - now.y]] as const] : []
      }),
    )
    for (const [element, [x, y]] of far) {
      const [cx, cy] = far.get(element.parentElement?.closest<HTMLElement>('[data-move]') as HTMLElement) ?? [0, 0]
      const [dx, dy] = [x - cx, y - cy]
      if (Math.abs(dx) < 0.5 && Math.abs(dy) < 0.5) continue
      // On a board that is drawn larger or smaller, a point of its own is not a point of the window.
      const drawn = element.offsetWidth ? boxOf(element).w / element.offsetWidth : 1
      running.set(element, element.animate({ transform: [`translate(${dx / drawn}px, ${dy / drawn}px)`, 'none'] }, timing('travel')))
    }
  } finally {
    within = false
  }
}

/** The cards of a board go to where a change puts them, each from where it is seen now and with the size it has there. One
    whose place stays goes on with the way it is on. The one in the hand is moved by the hand alone. In each place that is
    named in `data-glide` a sheet lies, and that is what moves. */
export function glide(change: () => void, inHand?: string) {
  const all = () => [...document.querySelectorAll<HTMLElement>('[data-glide]')]
  const seen = new Map(all().map((place) => [place, { box: boxOf(place.firstElementChild!), area: place.style.gridArea }]))
  const held = document.querySelector('.held')
  flushSync(change)
  for (const place of all()) {
    const was = seen.get(place)
    if (!was || (place !== held && place.dataset.glide !== inHand && was.area === place.style.gridArea)) continue
    const sheet = place.firstElementChild!
    running.get(sheet)?.cancel()
    if (place.dataset.glide === inHand || !lasts('travel')) continue
    const [from, to] = [was.box, boxOf(sheet)]
    const size = ({ w, h }: Box) => ({ width: `${w}px`, height: `${h}px` })
    running.set(sheet, sheet.animate(
      [{ translate: `${from.x - to.x}px ${from.y - to.y}px`, ...size(from) }, { translate: '0px 0px', ...size(to) }], timing('travel')))
  }
}

const between = (from: Box, to: Box) =>
  `translate(${from.x - to.x}px, ${from.y - to.y}px) scale(${Math.max(from.w, 1) / to.w}, ${Math.max(from.h, 1) / to.h})`

/** What was clicked becomes the panel: its surface grows out of there, and the words come with it. */
export function become(panel: HTMLElement, from: Box) {
  if (!lasts('travel')) return
  const surface = panel.querySelector<HTMLElement>('.surface')!
  running.get(surface)?.cancel()
  running.set(surface, surface.animate({ transform: [between(from, boxOf(panel)), 'none'] }, timing('travel')))
  panel.querySelector('.words')!.animate({ opacity: [0, 0, 1] }, timing('travel'))
}

/** The panel goes back into what it came from; when that is not to be seen, it only gives way. */
export function giveBack(from: Box, to: Box | null) {
  if (!lasts('travel')) return
  const ghost = document.createElement('div')
  ghost.className = 'card ghost'
  Object.assign(ghost.style, { left: `${from.x}px`, top: `${from.y}px`, width: `${from.w}px`, height: `${from.h}px` })
  document.body.append(ghost)
  const home = to && onScreen(to)
  const frames = home ? { transform: ['none', between(to, from)], opacity: [1, 0.9, 0] } : { opacity: [1, 0] }
  ghost.animate(frames, timing(home ? 'travel' : 'quick')).finished.finally(() => ghost.remove())
}
