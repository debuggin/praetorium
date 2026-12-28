// Where one is: a view with its filters, and the way gone in from there. All of it stands in the address, as in
// `#/agents?app=codex&way=agent:1~call:7~task:p-abcde`, so that every place can be opened again. The last thing of the
// way is the one in the panel. The browser's own history leads back and forward, whatever button is used for it.
import { tick } from 'svelte'
import { picks } from './picks.svelte.ts'
import { become, boxOf, giveBack, travel, type Box } from './move.ts'
import { tab } from './store.ts'

export type Kind = 'task' | 'memory' | 'agent' | 'call' | 'code' | 'project' | 'group'
type Entry = { key: string; depth: number; /** The address with which one came into the view. */ came: string }

function read(address = location.hash) {
  const [view, query] = address.replace(/^#\/?/, '').split('?')
  const words = new URLSearchParams(query)
  const way = (words.get('way') ?? '').split('~').filter(Boolean).map(decodeURIComponent)
  return { view: view || 'start', words, way }
}
/** What was chosen in a place, to be held against another; `opened` counts what is open in the panel as well. */
const said = ({ words }: ReturnType<typeof read>, opened = false) => [...words].filter(([name, value]) => value && name !== 'whole' && (opened || name !== 'way')).sort().join()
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
const address = () => location.hash || '#/start'

/** What each place looked like: how far it was scrolled, where one looked, what was folded. And the addresses of the way
    one went, by their depth. The browser keeps both for the tab, so that they outlive a reload. */
type Keeper = { save: () => unknown; load: (value: unknown) => void; /** One goes on from the place. */ leave?: () => void }
const STORE = 'praetorium.places'
const MOST = 100
const stored = JSON.parse(tab.getItem(STORE) ?? '{"sights":[],"trail":[]}') as { sights: [string, Record<string, unknown>][]; trail: string[] }
const sights = new Map(stored.sights)
const trail = stored.trail
const keepers = new Map<string, Keeper>()

/** Keeps a part of what is seen with each step of the way. It is asked for it when one leaves a place, and given it when
    one comes back; `undefined` means that the place is new and everything stands as it does at first. */
export function keeps(name: string, keeper: Keeper) {
  keepers.set(name, keeper)
  keeper.load(route.sight(name))
  return () => {
    if (keepers.get(name) === keeper) keepers.delete(name)
  }
}

class Route {
  now = $state.raw(read())
  /** The place whose sight is on the screen, and whether all of it has been brought back. */
  #key = ''
  #settled = true
  constructor() {
    this.#own()
    addEventListener('popstate', () => {
      this.#remember()
      this.#own()
      this.#turn(null, true)
    })
    addEventListener('pagehide', () => {
      this.#remember()
      tab.setItem(STORE, JSON.stringify({ sights: [...sights].slice(-MOST), trail }))
    })
  }
  #own() {
    // An address that was typed has no entry of ours yet.
    if (!entry()?.came) history.replaceState({ key: fresh(), depth: 0, came: address() } satisfies Entry, '')
    this.#key = entry().key
    trail[entry().depth] = address()
  }
  #remember() {
    // What is just being brought back is not yet what the place looks like.
    if (!this.#settled) return
    const sight = Object.fromEntries([...keepers].map(([name, { save }]) => [name, save()] as const).filter(([, value]) => value !== undefined))
    const all = { ...sights.get(this.#key), ...sight }
    sights.delete(this.#key)
    sights.set(this.#key, all)
    if (sights.size > MOST) sights.delete(sights.keys().next().value!)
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

  /** What this place looked like when it was left. */
  sight(name: string) {
    return sights.get(this.#key)?.[name]
  }

  #replace(to: string, came = entry().came) {
    history.replaceState({ ...entry(), came } satisfies Entry, '', to)
    trail[entry().depth] = to
  }
  /** One step on. What is opened from a place looks at first like that place; what one comes into anew does not. */
  #push(to: string, came: string, like: boolean) {
    this.#remember()
    for (const { leave } of keepers.values()) leave?.()
    const next: Entry = { key: fresh(), depth: entry().depth + 1, came }
    if (like) sights.set(next.key, { ...sights.get(this.#key) })
    history.pushState(next, '', to)
    this.#key = next.key
    trail.length = next.depth
    trail[next.depth] = to
  }
  /** Chooses something in the view: a project, a filter, a switch. That is a step, as opening something is. Typing is
      none (`step` is false): its last state is kept with the step it was done in. */
  set(words: Record<string, string>, step = true, way = this.way) {
    const next = to(this.view, { ...this.#words, ...words }, way)
    if (next === address()) return
    if (step) this.#push(next, entry().came, true)
    else this.#replace(next)
    travel(() => (this.now = read()))
  }
  /** Says in the address what the view shows by itself, when nothing was chosen. */
  settle(words: Record<string, string>) {
    const next = to(this.view, { ...this.#words, ...words }, this.way)
    this.#replace(next, entry().came === address() ? next : entry().came)
    this.now = read()
  }
  /** Comes into a view by an address. */
  go(to: string) {
    if (to === address()) return
    this.#push(to, to, false)
    this.#turn(null, true)
  }
  /** Whether the view is no longer as it was when one came in; without `opened` only what was chosen in it counts. */
  changed(opened = true) {
    const [now, came] = [this.now, read(entry().came)]
    return said(now, opened) !== said(came, opened)
  }
  /** Everything as it was when one came into the view. It is a step, so that the way back undoes it. */
  startOver() {
    this.#push(entry().came, entry().came, false)
    this.#turn(null, true)
  }
  /** Goes into a thing from where it was clicked: from the view the way begins anew, from the panel it goes on. Each is
      a step. `through` is for going through a list from one to the next, which is one step together. */
  open(thing: string, from: Box | null, inPanel: boolean, { words = {}, through = false }: { words?: Record<string, string>; through?: boolean } = {}) {
    if (thing === this.last) return
    const known = this.way.indexOf(thing)
    if (inPanel && known >= 0) return this.back(known + 1)
    const next = to(this.view, { ...this.#words, ...words }, inPanel ? [...this.way, thing] : [thing])
    if (through && this.way.length === 1) this.#replace(next)
    else this.#push(next, entry().came, true)
    this.#turn(from)
  }
  /** Out to where the way had so many steps: to the last place in this view that was so. */
  back(steps: number) {
    if (steps >= this.way.length) return
    const way = this.way.slice(0, steps)
    const { depth, came } = entry()
    for (let at = depth - 1; at >= 0 && trail[at]; at--) {
      const place = read(trail[at])
      if (place.view !== this.view) break
      // What was chosen since stays chosen: only a place with the same filters is the one that one means.
      if (said(place) === said(this.now) && place.way.join('~') === way.join('~')) return history.go(at - depth)
    }
    this.#push(to(this.view, this.#words, way), came, true)
    this.#turn()
  }

  #turn(from: Box | null = null, load = false) {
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
    if (load) this.#settled = false
    if (same) travel(() => (this.now = next))
    else this.now = next
    void tick().then(() => {
      // A view that has just come has asked for its sight itself.
      if (load && same) for (const [name, { load }] of keepers) load(this.sight(name))
      this.#settled = true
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
    // The keys j and k click a row by themselves.
    route.open(thing, boxOf(link), !!link.closest('.panel'), { through: !event.isTrusted })
    // Opened by the keyboard: that goes on in the panel. Going through a list with j and k stays in the list.
    if (event.isTrusted && !event.detail) intoPanel()
  }
  else route.go(link.getAttribute('href')!)
}

/** Keeps how far an element was scrolled, and brings it back there when one comes back to the place. */
export function keep(name: string) {
  return (element: HTMLElement) => {
    let wanted = 0
    let left = 0
    // What stands in it may still be on its way.
    const reach = () => {
      if (!left) return
      left--
      if (element.scrollHeight - element.clientHeight < wanted) return void setTimeout(reach, 25)
      element.scrollTop = wanted
      left = 0
    }
    const byHand = () => (left = 0)
    element.addEventListener('wheel', byHand, { passive: true })
    const end = keeps(name, {
      save: () => (left ? wanted : element.scrollTop),
      load(value) {
        wanted = (value as number | undefined) ?? 0
        left = 100
        reach()
      },
    })
    return () => (end(), element.removeEventListener('wheel', byHand))
  }
}

/** A value of a view that is kept with each step, such as what is folded. */
export function kept<T>(name: string, first: T) {
  let is = $state.raw(first)
  const end = keeps(name, { save: () => is, load: (value) => (is = (value as T | undefined) ?? first) })
  $effect(() => end)
  return {
    get is() {
      return is
    },
    set is(value: T) {
      is = value
    },
  }
}
