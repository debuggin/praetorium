// Where one is: a view with its filters, and the way gone in from there. All of it stands in the address, as in
// `#/agents?app=codex&way=agent:1~call:7~task:p-abcde`, so that every place can be opened again. The last thing of the
// way is the one in the panel. The browser's own history leads back and forward, whatever button is used for it.
//
// Every place is kept until one comes back to it: the menu leads to a view where one left it. What opens over a page is a
// place of its own on the way, so that back closes it and leaves the page.
import { tick } from 'svelte'
import { picks } from './picks.svelte.ts'
import { become, boxOf, giveBack, travel, type Box } from './move.ts'
import { tab } from './store.ts'
import { tip } from './tip.svelte.ts'

export type Kind = 'task' | 'memory' | 'agent' | 'call' | 'code' | 'project' | 'group'
type Entry = {
  /** The place. What opens over it stands at the same one. */
  key: string
  depth: number
  /** The address with which one came into the view. */
  came: string
  /** What is open over the page, the last one on top. */
  top: string[]
  /** What was open before, when the step was made only by opening something. What is chosen there takes the step. */
  over?: string[]
}
/** Something that opens over the page. What cannot be opened again by its name alone has no `show`. */
export type Layer = {
  show?: () => void
  hide: () => void
  /** Whether something would be lost by closing it; then one is asked first, and goes on with `go`. */
  loses?: () => boolean
  ask?: (go?: () => void) => void
}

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
/** The same place, opened from a board. */
const within = ({ view, words, way }: ReturnType<typeof read>, board: string) => to(view, { ...Object.fromEntries(words), board }, way)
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

/** A window that was opened for a board says so in its address (src/window.rs). */
export const ownWindow = new URLSearchParams(location.search).get('app') === '1'
const isBare = (view: string) => /^(widget|card)(\/|$)/.test(view)
const isBoard = (view: string) => isBare(view) || /^board(\/|$)/.test(view)

let count = 0
const fresh = () => `${Date.now().toString(36)}.${count++}`
const entry = () => history.state as Entry
const address = () => location.hash || '#/start'
const equal = (a: string[], b: string[]) => a.join() === b.join()
/** Whether what was opened with this step is closed again. */
const ended = ({ top, over }: Entry) => !!over && top.every((name) => over.includes(name))

/** What each place looked like: how far it was scrolled, where one looked, what was folded. And the addresses of the way
    one went, by their depth. The browser keeps both for the tab, so that they outlive a reload. */
type Keeper = { save: () => unknown; load: (value: unknown) => void; /** One goes on from the place. */ leave?: () => void }
const STORE = 'praetorium.places'
const MOST = 100
type Left = { to: string; came: string; key: string }
const stored = JSON.parse(tab.getItem(STORE) ?? '{}') as { sights?: [string, Record<string, unknown>][]; trail?: string[]; left?: [string, Left][] }
const sights = new Map(stored.sights)
const trail = stored.trail ?? []
/** Where one was last in each view. */
const left = new Map(stored.left)
const layers = new Map<string, Layer>()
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
  /** The step whose place is on the screen, with its address, and whether all of its sight has been brought back. */
  #is!: Entry & { to: string }
  #settled = true
  constructor() {
    // An address that was typed has no entry of ours yet. What was open over the page is not after a reload.
    this.#write({ ...(entry()?.came ? entry() : { key: fresh(), depth: 0, came: address() }), top: [] }, address())
    addEventListener('popstate', () => this.#step())
    addEventListener('pagehide', () => {
      this.#remember()
      tab.setItem(STORE, JSON.stringify({ sights: [...sights].slice(-MOST), trail, left: [...left] }))
    })
  }
  #write({ key, depth, came, top, over }: Entry, to: string, push = false) {
    const next: Entry = { key, depth, came, top, ...(over && { over }) }
    history[push ? 'pushState' : 'replaceState'](next, '', to)
    if (push) trail.length = depth
    trail[depth] = to
    left.set(read(to).view, { to, came, key })
    this.#is = { ...next, to }
  }
  /** The browser has gone to another step. */
  #step() {
    // What a small panel that closes held is hidden without a change to the page that could be seen.
    tip.gone()
    const was = this.#is
    const here: Entry = entry()?.came ? { ...entry(), top: entry().top ?? [] } : { key: fresh(), depth: was.depth + 1, came: address(), top: [] }
    const same = here.key === was.key
    const back = here.depth < was.depth
    // Back opens nothing, it only closes; forward opens again what can be.
    const top = here.top.filter((name) => was.top.includes(name) || (!back && layers.get(name)?.show))
    const loses = was.top.find((name) => !(same && top.includes(name)) && layers.get(name)?.loses?.())
    if (loses) {
      this.#write({ ...was, depth: here.depth + 1, over: same ? was.over : undefined }, was.to, true)
      return layers.get(loses)!.ask!(same ? undefined : () => history.back())
    }
    this.#remember()
    this.#write({ ...here, top, ...(same && { came: was.came }) }, same ? was.to : address())
    // A step that shows nothing else than what is seen already, or was only made to open something, is none.
    if (back && (same ? equal(top, was.top) : ended(this.#is))) {
      if (!same) this.#is = { ...was, depth: here.depth }
      return history.back()
    }
    for (const name of was.top.toReversed()) if (!top.includes(name)) layers.get(name)?.hide()
    if (!same) this.#turn(null, true)
    for (const name of top) if (!was.top.includes(name)) layers.get(name)!.show!()
  }
  /** What lies on top of the page, if anything does. */
  get top() {
    return this.#is.top.at(-1)
  }
  /** Tells how something that opens over the page is opened and closed. */
  lays(name: string, layer: Layer) {
    layers.set(name, layer)
    return () => {
      if (layers.get(name) === layer) layers.delete(name)
    }
  }
  /** Something has opened over the page. */
  opens(name: string) {
    const { to, ...is } = this.#is
    if (is.top.includes(name)) return
    const again = ended(is) && trail.length === is.depth + 1
    this.#write({ ...is, depth: again ? is.depth : is.depth + 1, over: is.top, top: [...is.top, name] }, to, !again)
  }
  /** It has closed, whatever closed it. */
  closes(name: string) {
    const { to, ...is } = this.#is
    if (is.top.includes(name)) this.#write({ ...is, top: is.top.filter((one) => one !== name) }, to)
  }
  #remember() {
    // What is just being brought back is not yet what the place looks like.
    if (!this.#settled) return
    const { key } = this.#is
    const sight = Object.fromEntries([...keepers].map(([name, { save }]) => [name, save()] as const).filter(([, value]) => value !== undefined))
    const all = { ...sights.get(key), ...sight }
    sights.delete(key)
    sights.set(key, all)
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
    return sights.get(this.#is.key)?.[name]
  }

  #replace(to: string, came = this.#is.came) {
    // With another address it is a step of its own, however it was made.
    this.#write({ ...this.#is, came, over: undefined }, to)
  }
  /** One step on. What is opened from a place looks at first like that place, `like`; what one comes into anew does not. */
  #push(to: string, came: string, like?: string) {
    this.#remember()
    for (const { leave } of keepers.values()) leave?.()
    const { depth, top, over } = this.#is
    const instead = !!over && trail.length === depth + 1
    const key = fresh()
    if (like) sights.set(key, { ...sights.get(like) })
    this.#write({ key, depth: instead ? depth : depth + 1, came, top }, to, !instead)
  }
  /** Chooses something in the view: a project, a filter, a switch. That is a step, as opening something is. Typing is
      none (`step` is false): its last state is kept with the step it was done in. */
  set(words: Record<string, string>, step = true, way = this.way) {
    const next = to(this.view, { ...this.#words, ...words }, way)
    if (next === address()) return
    if (step) this.#push(next, this.#is.came, this.#is.key)
    else this.#replace(next)
    travel(() => (this.now = read()))
  }
  /** Says in the address what the view shows by itself, when nothing was chosen. */
  settle(words: Record<string, string>) {
    const next = to(this.view, { ...this.#words, ...words }, this.way)
    this.#replace(next, this.#is.came === address() ? next : this.#is.came)
    this.now = read()
  }
  /** The board that this window or widget is there for. What is opened from it names it in its own address. */
  get board() {
    if (!isBoard(this.view)) return this.ask('board')
    return ownWindow || isBare(this.view) ? this.view : ''
  }
  /** Back to that board, as it was left. */
  toBoard() {
    const { board } = this
    const { depth } = this.#is
    for (let at = depth - 1; at >= 0 && trail[at]; at--) {
      const place = read(trail[at])
      if (place.view === board && !place.way.length) return history.go(at - depth)
    }
    this.go(to(board))
  }
  /** Comes into a view by an address. */
  go(wanted: string, was?: Left) {
    const place = read(wanted)
    const to = this.board && !isBoard(place.view) ? within(place, this.board) : wanted
    if (to === address()) return
    const loses = this.#is.top.map((name) => layers.get(name)).find((layer) => layer?.loses?.())
    if (loses) return loses.ask!(() => this.go(to, was))
    this.#push(to, was?.came ?? to, was?.key)
    this.#turn(null, true)
  }
  /** The address of a view as one left it; that of the view one is in shows it without what is opened in it. */
  leads(view: string) {
    return view === this.view ? to(view, this.#words) : (left.get(view)?.to ?? to(view))
  }
  /** Comes into a view by the menu: where one left it, and from an opened thing out to its list. */
  visit(view: string) {
    if (view === this.view) this.back(0)
    else this.go(this.leads(view), left.get(view))
  }
  /** Whether the view is no longer as it was when one came in; without `opened` only what was chosen in it counts. */
  changed(opened = true) {
    const [now, came] = [this.now, read(this.#is.came)]
    return said(now, opened) !== said(came, opened)
  }
  /** Everything as it was when one came into the view. It is a step, so that the way back undoes it. */
  startOver() {
    this.#push(this.#is.came, this.#is.came)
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
    else this.#push(next, this.#is.came, this.#is.key)
    this.#turn(from)
  }
  /** Out to where the way had so many steps: to the last place in this view that was so. */
  back(steps: number) {
    if (steps < 0 || steps >= this.way.length) return
    const way = this.way.slice(0, steps)
    const { depth, came } = this.#is
    for (let at = depth - 1; at >= 0 && trail[at]; at--) {
      const place = read(trail[at])
      if (place.view !== this.view) break
      // What was chosen since stays chosen: only a place with the same filters is the one that one means.
      if (said(place) === said(this.now) && place.way.join('~') === way.join('~')) return history.go(at - depth)
    }
    this.#push(to(this.view, this.#words, way), came, this.#is.key)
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

/** What makes a link of the menu lead to a view as one left it. A board has an address of its own, and Boards the usual one. */
export const intoView = (view: string) => (view === 'board' ? { href: to(view) } : { href: route.leads(view), 'data-view': view })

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
  else if (link.dataset.view) route.visit(link.dataset.view)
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
