// Where one is: a view with its filters, and the way gone in from there. All of it stands in the address, as in
// `#/agents?app=codex&way=agent:1~call:7~task:p-abcde`, so that every place can be opened again. The last thing of the
// way is the one in the panel. The browser's own history leads back and forward, whatever button is used for it.
import { tick } from 'svelte'
import { picks } from './picks.svelte.ts'
import { become, boxOf, giveBack, travel, type Box } from './move.ts'

export type Kind = 'task' | 'memory' | 'agent' | 'call' | 'code' | 'project' | 'group'
type Entry = { key: string; depth: number }

function read() {
  const [view, query] = location.hash.replace(/^#\/?/, '').split('?')
  const words = new URLSearchParams(query)
  const way = (words.get('way') ?? '').split('~').filter(Boolean).map(decodeURIComponent)
  return { view: view || 'start', words, way }
}
export function to(view: string, words: Record<string, string> = {}, way: string[] = []) {
  // `~` parts the steps of a way, so within a step it is written otherwise. What an address may hold as it is stays readable.
  const step = (thing: string) => thing.replace(/[%~]/g, (c) => (c === '%' ? '%25' : '%7E'))
  const all = Object.entries({ ...words, way: way.map(step).join('~') }).filter(([, value]) => value)
  const plain = { '%3A': ':', '%2F': '/', '%7E': '~', '%2C': ',' }
  const query = new URLSearchParams(all).toString().replace(/%(?:3A|2F|7E|2C)/g, (code) => plain[code as keyof typeof plain])
  return `#/${view}${query ? `?${query}` : ''}`
}
export const split = (thing: string): [Kind, string] => [thing.slice(0, thing.indexOf(':')) as Kind, thing.slice(thing.indexOf(':') + 1)]

/** Things that are drawn and have no element of their own tell here where they stand. */
export const drawn = new Set<(thing: string) => Box | null>()
function placeOf(thing: string): Box | null {
  // What stands in the panel is nearer than what stands in the view.
  const found = [...document.querySelectorAll<HTMLElement>(`[data-in="${CSS.escape(thing)}"]`)].findLast((element) => element.checkVisibility())
  if (found) return boxOf(found)
  for (const ask of drawn) {
    const box = ask(thing)
    if (box) return box
  }
  return null
}

let count = 0
const fresh = () => `${Date.now().toString(36)}.${count++}`
const entry = () => history.state as Entry
/** Scroll positions and the like of each place, so that the way back leads to the same sight. */
const sights = new Map<string, Record<string, unknown>>()

class Route {
  now = $state.raw(read())
  constructor() {
    const own = () => history.state?.key || history.replaceState({ key: fresh(), depth: 0 } satisfies Entry, '')
    own()
    // An address that was typed has no entry of ours yet.
    addEventListener('popstate', () => (own(), this.#turn()))
  }
  get view() {
    return this.now.view
  }
  get way() {
    return this.now.way
  }
  get last(): string {
    return this.now.way.at(-1) ?? ''
  }
  ask(name: string) {
    return this.now.words.get(name) ?? ''
  }
  /** The sets that are switched off in the view, by their names; `usual` are those that nobody has to switch off. */
  hides(usual = '') {
    const hidden = this.ask('hide') || usual
    return new Set(hidden === 'none' ? [] : hidden.split(',').filter(Boolean))
  }
  /** Switches a set off, or on again. */
  flip(name: string, usual = '') {
    const hidden = this.hides(usual)
    if (!hidden.delete(name)) hidden.add(name)
    this.set({ hide: hidden.size || !usual ? [...hidden].join(',') : 'none' })
  }
  get #words() {
    const words = Object.fromEntries(this.now.words)
    delete words.way
    return words
  }

  /** What this place looked like; or with a value, keeps it. */
  sight(name: string, value?: unknown) {
    const { key } = entry()
    if (value === undefined) return sights.get(key)?.[name]
    sights.set(key, { ...sights.get(key), [name]: value })
  }

  /** Changes the filters of the view; each change takes the place of the one before it. */
  set(words: Record<string, string>) {
    history.replaceState(entry(), '', to(this.view, { ...this.#words, ...words }, this.way))
    travel(() => (this.now = read()))
  }
  #push(address: string, same: boolean) {
    const { key, depth } = entry()
    const next: Entry = { key: fresh(), depth: depth + 1 }
    if (same) sights.set(next.key, { ...sights.get(key) })
    history.pushState(next, '', address)
  }
  go(address: string) {
    this.#push(address, address.replace(/^#\/?/, '').split('?')[0] === this.view)
    this.#turn()
  }
  /** Goes into a thing from where it was clicked: from the view the way begins anew, from the panel it goes on. */
  open(thing: string, from: Box | null, inPanel: boolean) {
    if (thing === this.last) return
    const known = this.way.indexOf(thing)
    if (inPanel && known >= 0) return this.back(known + 1)
    const address = to(this.view, this.#words, inPanel ? [...this.way, thing] : [thing])
    // Going from one thing of a list to the next is no step deeper.
    if (!inPanel && this.way.length === 1) history.replaceState(entry(), '', address)
    else this.#push(address, true)
    this.#turn(from)
  }
  /** Back to the place where the way had so many steps. */
  back(steps: number) {
    const far = this.way.length - steps
    if (far <= 0) return
    if (entry().depth >= far) return history.go(-far)
    history.replaceState(entry(), '', to(this.view, this.#words, this.way.slice(0, steps)))
    this.#turn()
  }

  #turn(from: Box | null = null) {
    const [old, next] = [this.now, read()]
    const panel = () => document.querySelector<HTMLElement>('.panel')
    const [was, is] = [old.way.at(-1), next.way.at(-1)]
    const same = old.view === next.view
    const out = was && was !== is && next.way.length < old.way.length
    const held = document.activeElement
    const inPanel = !!held?.closest('.panel')
    const surface = out && same ? panel()?.querySelector('.surface') : null
    const leaves = surface && boxOf(surface)
    const source = !same || out || !is || is === was ? null : (from ?? placeOf(is))
    if (same) travel(() => (this.now = next))
    else this.now = next
    void tick().then(() => {
      const now = panel()
      // The keyboard goes back to what the panel came from.
      if (inPanel && !held!.isConnected) {
        const back = now?.querySelector<HTMLElement>('.inner') ?? document.querySelector<HTMLElement>(`[data-in="${CSS.escape(was!)}"], .graph canvas`)
        back?.focus({ preventScroll: true })
      }
      if (source && now) become(now, source)
      else if (leaves) giveBack(leaves, placeOf(was!))
    })
  }
}
export const route = new Route()

/** What makes a link lead into a thing. A click is taken by `follow`; opened in a new tab it leads there as well. */
export const into = (thing: string) => ({
  href: to(route.view, {}, [thing]),
  'data-in': thing,
  'aria-current': (route.last === thing || undefined) as true | undefined,
})

export const intoPanel = () => void tick().then(() => document.querySelector<HTMLElement>('.panel .inner')?.focus({ preventScroll: true }))

/** Takes the clicks on all links of the pages. */
export function follow(event: MouseEvent) {
  if (event.defaultPrevented || event.button || event.altKey) return
  const link = (event.target as Element).closest<HTMLElement>('a[href^="#/"]')
  if (!link) return
  // With Ctrl or Shift a row is chosen beside others; the middle button opens a tab.
  const choose = event.ctrlKey || event.metaKey || event.shiftKey
  if (choose && !link.closest('.hold')) return
  event.preventDefault()
  if (choose) return picks.take(link, event.shiftKey)
  const thing = link.dataset.in
  if (thing) {
    route.open(thing, boxOf(link), !!link.closest('.panel'))
    // Opened by the keyboard: that goes on in the panel. Going through a list with j and k stays in the list.
    if (event.isTrusted && !event.detail) intoPanel()
  }
  else route.go(link.getAttribute('href')!)
}

/** Keeps how far an element was scrolled, and brings it back there when one comes back to the place. */
export function keep(name: string) {
  return (element: HTMLElement) => {
    const wanted = route.sight(name) as number | undefined
    let left = wanted ? 60 : 0
    const reach = () => {
      if (!left || !wanted) return
      left--
      if (element.scrollHeight - element.clientHeight >= wanted) (element.scrollTop = wanted), (left = 0)
      else setTimeout(reach, 25)
    }
    reach()
    const note = () => left || route.sight(name, element.scrollTop)
    element.addEventListener('scroll', note, { passive: true })
    return () => element.removeEventListener('scroll', note)
  }
}
