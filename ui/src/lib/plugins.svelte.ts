// The plugins: what each brings, by its settings file, and what a script of theirs is given. docs/writing-plugins.md says it
// for those who write them, and whoever changes something here changes it there.
import { own as sizes } from './auto.ts'
import { boards, local } from './boards.svelte.ts'
import { data, get } from './data.svelte.ts'
import { named, valuesOf, type Answer, type Raw } from './live.ts'
import { phone, touch } from './phone.ts'
import { keep, keeps, route, to } from './route.svelte.ts'
import { theme } from './theme.svelte.ts'

type Part = { key: string; name: string }
export type Plugin = {
  key: string
  name: string
  /** Why it cannot be used. Then it has nothing of what follows. */
  wrong?: string
  style?: string | null
  settings?: Record<string, unknown>
  pages?: (Part & { icon?: string | null; /** Whether a board can have it beside its cards. */ board: boolean })[]
  widgets?: (Part & { size?: [number, number] | null; page?: string | null })[]
  details?: Part[]
}
export type Kind = 'pages' | 'widgets' | 'details'
type Words = Record<string, string>

/** `telemetry/metric?metric=cpu`: whose it is, which of its parts, and the words. */
export function read(text: string) {
  const [path, query] = text.split('?')
  const [plugin = '', name = '', ...rest] = path.split('/')
  return { plugin, name, rest: rest.join('/'), words: Object.fromEntries(new URLSearchParams(query)) as Words }
}
/** A widget as a board keeps it. The words stand in one order, so that the same card is the same text. */
export function sourceOf(plugin: string, widget: string, words: Words = {}) {
  const all = Object.entries(words).filter(([, value]) => value).sort(([a], [b]) => (a < b ? -1 : 1))
  return `plugin:${plugin}/${widget}${all.length ? `?${new URLSearchParams(all)}` : ''}`
}
export const isPlugin = (source: string) => source.startsWith('plugin:')

class Plugins {
  all = $state.raw<Plugin[]>([])
  /** Whether it is known which there are. */
  ready = $state(false)
  wrong = $state('')
  byKey = $derived(new Map(this.all.map((plugin) => [plugin.key, plugin])))
  /** For the menu. One that cannot be used stands there too, and its page says why. */
  pages = $derived(this.all.flatMap(({ key, name, wrong, pages }) => (wrong ? [{ key: `plugin/${key}`, name, icon: '' }] : pages!.map((page) => ({ key: `plugin/${key}/${page.key}`, name: page.name, icon: page.icon ?? '' })))))
  /** All widgets, as cards that nothing was chosen for yet. */
  cards = $derived(this.all.flatMap(({ key, widgets }) => (widgets ?? []).map((widget) => sourceOf(key, widget.key))))
  /** All pages that a board can have beside its cards. */
  boards = $derived(this.all.flatMap(({ key, pages }) => (pages ?? []).filter(({ board }) => board).map((page) => sourceOf(key, page.key))))

  async read() {
    try {
      const { all, wrong } = await get<{ all: Plugin[]; wrong: string | null }>('plugins')
      if (JSON.stringify(all) !== JSON.stringify(this.all)) this.all = all
      for (const { key, widgets } of all) for (const { key: name, size } of widgets ?? []) if (size) sizes.set(sourceOf(key, name), [size])
      this.wrong = wrong ?? ''
      this.ready = true
    } catch (e) {
      if (!this.ready) this.wrong = (e as Error).message
    }
  }
  part(plugin: string, kind: Kind, name: string) {
    return (this.byKey.get(plugin)?.[kind] as Part[] | undefined)?.find(({ key }) => key === name)
  }
  /** What a card of a board is called, or a page beside the cards. */
  title(source: string, kind: Kind = 'widgets') {
    const { plugin, name } = read(source.slice('plugin:'.length))
    return this.part(plugin, kind, name)?.name ?? `${plugin}, ${name}`
  }
  /** Why there is nothing to show of a part; empty when there is. */
  lacks(plugin: string, kind: Kind, name: string) {
    if (!this.ready) return this.wrong
    const own = this.byKey.get(plugin)
    if (!own) return `The plugin ${plugin} is not in Praetorium's folder for plugins. When it was put there just now, restart Praetorium.`
    if (own.wrong) return own.wrong
    return this.part(plugin, kind, name) ? '' : `${own.name} has no ${kind.slice(0, -1)} ${name}.`
  }
}
export const plugins = new Plugins()

/** What a plugin's function may give back: what is to be done at the end, or that and what is to be done at a change. */
type Given = void | (() => void) | { change?: () => void; end?: () => void }
type Script = Partial<Record<Kind | 'boards', Record<string, (element: HTMLElement, praetorium: Praetorium) => Given | Promise<Given>>>>

const KNOWN = /^(task|memory|agent|call|project|code|plugin):./
/** The words of an address that are praetorium's own. */
const OWN = ['way', 'whole', 'board']

export type Place = {
  plugin: string
  kind: Kind
  name: string
  element: HTMLElement
  words: () => Words
  /** Chooses the words of a page beside the cards of a board. All other places have theirs from the address or the card. */
  say?: (words: Words, step: boolean) => void
  id: string
  title: (text: string) => void
  /** Says what is wrong with one matter, and with '' that it is over. */
  says: (what: string, wrong: string) => void
}

const messageOf = (e: unknown) => (e instanceof Error ? e.message : String(e))
/** What went wrong in a script, with its line there when that is known. */
export function faultOf(plugin: string, e: unknown) {
  const at = (e instanceof Error && e.stack?.match(new RegExp(`/plugins/${plugin}/([^\\s)?]+?:\\d+)`))?.[1]) || ''
  return `${e instanceof Error && e.name !== 'Error' ? `${e.name}: ` : ''}${messageOf(e)}${at ? ` (${at})` : ''}`
}

const styles = new Map<string, Promise<void>>()
function styled({ key, style }: Plugin) {
  if (!style) return
  if (!styles.has(key))
    styles.set(key, new Promise((done) => {
      const link = Object.assign(document.createElement('link'), { rel: 'stylesheet', href: `/plugins/${key}/${style}`, onload: () => done(), onerror: () => done() })
      document.head.append(link)
    }))
  return styles.get(key)
}

/** The places that are on the page, to tell of a fault in a plugin that nobody caught. */
const places = new Set<Place>()
/** Whose a fault is that came out of what praetorium gives a place. */
const whose = new WeakMap<object, Place>()
/** What the user does just now. While it is being handled, a fault is that of the place it is done in. */
let doing: Event | undefined
for (const name of ['click', 'input', 'change', 'submit', 'keydown', 'keyup', 'pointerdown', 'pointermove', 'pointerup']) addEventListener(name, (event) => (doing = event), true)
function uncaught(e: unknown, file = '') {
  const text = `${file} ${e instanceof Error ? e.stack : ''}`
  const all = [...places].filter(({ plugin }) => text.includes(`/plugins/${plugin}/`))
  const own = (typeof e === 'object' && e && whose.get(e)) || (doing?.eventPhase ? all.find(({ element }) => element.contains(doing!.target as Node)) : undefined)
  // Of what goes on by itself, as after a timer, nobody can tell the place, so all of the plugin's say it.
  for (const place of own ? [own] : all) place.says('script', faultOf(place.plugin, e))
}
addEventListener('error', (event) => uncaught(event.error ?? event.message, event.filename))
addEventListener('unhandledrejection', (event) => uncaught(event.reason))

/** A browser has six lines to praetorium. What plugins ask once takes three at most, however slow their sources are. */
let free = 3
const queue: (() => void)[] = []
async function inTurn<T>(does: () => Promise<T>) {
  if (!free) await new Promise<void>((next) => queue.push(next))
  else free--
  try {
    return await does()
  } finally {
    const next = queue.shift()
    if (next) next()
    else free++
  }
}

/** What stands in docs/writing-plugins.md as `praetorium`. */
class Praetorium {
  #place: Place
  #ends: (() => void)[] = []
  #over = false
  /** What it asks again and again, each with what ends that while the place is seen. */
  #lives = new Set<{ begin: () => () => void; end?: () => void }>()
  #seen: boolean
  /** What it asked once while nobody saw it. */
  #waits: (() => void)[] = []
  constructor(place: Place, seen: boolean) {
    this.#place = place
    this.#seen = seen
  }
  /** A place that is not seen asks for nothing and stays as it is. When it is seen, it goes on. */
  static sees(praetorium: Praetorium, seen: boolean) {
    if (praetorium.#seen === seen) return
    praetorium.#seen = seen
    for (const one of praetorium.#lives) one.end = seen ? one.begin() : void one.end?.()
    if (seen) for (const go of praetorium.#waits.splice(0)) go()
  }
  /** It ends with its place: what is still running is let go. */
  static end(praetorium: Praetorium) {
    praetorium.#over = true
    for (const end of praetorium.#ends.splice(0)) end()
  }
  get settings() {
    return plugins.byKey.get(this.#place.plugin)?.settings ?? {}
  }
  get theme() {
    return theme.now
  }
  get phone() {
    return phone.current
  }
  /** Whether it is used by finger: on a phone or a tablet, and on every board. */
  get touch() {
    return touch || route.onBoard
  }
  get private() {
    return new URLSearchParams(location.search).get('private') === '1'
  }
  get words(): Words {
    return { ...this.#place.words() }
  }
  get id() {
    return this.#place.id
  }

  async #mine<T>(does: () => Promise<T>) {
    try {
      return await does()
    } catch (e) {
      if (e instanceof Error) whose.set(e, this.#place)
      throw e
    }
  }

  /** Asks a query of the settings file once. */
  async ask(query: string, values: Record<string, unknown> = {}): Promise<Answer> {
    if (!this.#seen) await new Promise<void>((go) => this.#waits.push(go))
    return this.#mine(async () => named(await inTurn(() => get<Raw>(`plugin/${this.#place.plugin}/${encodeURIComponent(query)}`, { values: valuesOf(values) }))))
  }
  /** Shows its answer, and each new one, until the place or `stop` ends it. */
  live(query: string, values: Record<string, unknown>, show: (answer: Answer) => unknown, wrong?: ((message: string) => unknown) | null, { every = 0 } = {}) {
    if (this.#over) return () => {}
    const { plugin, says } = this.#place
    const what = `${query} ${valuesOf(values)} ${every}`
    /** A fault in what the plugin does with an answer is the plugin's, and goes no further. */
    const safely = async (what: string, does: () => unknown) => {
      try {
        await does()
        says(what, '')
      } catch (e) {
        says(what, faultOf(plugin, e))
        console.error(e)
      }
    }
    const begin = () => data.answers.watch(plugin, query, values, every, {
      show: (answer) => (says(what, ''), void safely(`${what} shown`, () => show(answer))),
      wrong: (message) => (wrong ? void safely(`${what} shown`, () => wrong(message)) : says(what, message)),
    })
    const one = { begin, end: this.#seen ? begin() : undefined }
    this.#lives.add(one)
    const stop = () => {
      one.end?.()
      this.#lives.delete(one)
      this.#ends = this.#ends.filter((one) => one !== stop)
      says(what, '')
    }
    this.#ends.push(stop)
    return stop
  }

  /** Changes the words of the page's address, or of the card on its board. */
  set(words: Record<string, string | number | null | undefined>, { step = true } = {}) {
    return this.#mine(() => this.#set(words, step))
  }
  async #set(words: Record<string, string | number | null | undefined>, step: boolean) {
    const { kind, plugin, name } = this.#place
    const bad = Object.keys(words).find((name) => OWN.includes(name) || !/^[\w-]+$/.test(name))
    if (bad) throw new Error(`"${bad}" cannot be a word of an address here`)
    const next = Object.fromEntries(Object.entries(words).map(([name, value]) => [name, value === null || value === undefined ? '' : String(value)]))
    if (this.#place.say) return this.#place.say(next, step)
    if (kind === 'pages' || (kind === 'widgets' && boards.alone !== null)) return route.set(next, step && kind === 'pages')
    if (kind === 'details') throw new Error('a detail has no words to set')
    if (!this.sets) throw new Error("only Praetorium's own machine can change a board")
    const was = this.#place.words()
    await boards.turnInto(sourceOf(plugin, name, was), sourceOf(plugin, name, { ...was, ...next }))
  }
  get sets() {
    const { kind } = this.#place
    return kind === 'pages' || (kind === 'widgets' && (boards.alone !== null || local))
  }

  /** One of the plugin's own details, as a thing. */
  own(detail: string, id: string) {
    return `plugin:${this.#place.plugin}/${detail}/${id}`
  }
  #known(thing: string) {
    if (!KNOWN.test(thing)) throw new Error(`"${thing}" is no thing that opens. It is written as in task:p-5tb8e`)
    return thing
  }
  href(thing: string) {
    return to(route.view, this.#kept(), [this.#known(thing)])
  }
  #kept() {
    const { way, whole, ...words } = Object.fromEntries(route.now.words)
    return words
  }
  /** A row that opens a thing at the side. */
  link(thing: string, ...inside: (string | Node)[]) {
    const link = Object.assign(document.createElement('a'), { className: 'row who', href: this.href(thing) })
    link.dataset.in = thing
    if (route.last === thing) link.setAttribute('aria-current', 'true')
    link.append(...(inside.length ? inside : [thing.slice(thing.indexOf(':') + 1)]))
    return link
  }
  open(thing: string) {
    route.open(this.#known(thing), !!this.#place.element.closest('.panel'))
  }
  /** The address of one of the plugin's pages. Beside the cards of a board a page, and what is opened from it, lead to it there. */
  page(name: string, words: Words = {}) {
    const { plugin, kind, name: own, say } = this.#place
    const source = sourceOf(plugin, name)
    if (say ? own === name : kind === 'details' && boards.pages[boards.at - 1] === source) return to(boards.view(source), words)
    return to(`plugin/${this.#place.plugin}/${name}`, words)
  }

  title(text: string) {
    this.#place.title(String(text))
  }
  get pins() {
    return local && !route.view.startsWith('board') && !boards.bare
  }
  pin(widget: string, words: Words = {}) {
    if (this.pins) boards.pin = sourceOf(this.#place.plugin, widget, words)
  }
  /** Keeps how far an element was scrolled for the way back, or whatever `save` gives and `load` takes. */
  keep(name: string, what: HTMLElement | { save: () => unknown; load: (value: unknown) => void }) {
    if (this.#over) return
    const { plugin, kind, name: own, id } = this.#place
    const key = ['plugin', plugin, kind, own, id, name].join(' ')
    this.#ends.push(what instanceof HTMLElement ? keep(key)(what) : keeps(key, what))
  }
}
export type { Praetorium }

/** Lets a plugin draw one of its parts. What goes wrong there is said in the place and goes no further. */
export function begin(place: Place, seen: boolean) {
  const { plugin, kind, name, element, says } = place
  const praetorium = new Praetorium(place, seen)
  let is: Exclude<Given, void | (() => void)> | null = null
  let over = false
  places.add(place)
  const finish = () => {
    try {
      is?.end?.()
    } catch (e) {
      console.error(e)
    }
  }
  void (async () => {
    try {
      await styled(plugins.byKey.get(plugin)!)
      const script: Script = await import(/* @vite-ignore */ `/plugins/${plugin}/plugin.js`)
      if (over) return
      const draw = (place.say && script.boards?.[name]) || script[kind]?.[name]
      if (typeof draw !== 'function') return says('script', `plugin.js does not give a function for this, as export const ${kind} = { ${/^[a-z]\w*$/i.test(name) ? name : `'${name}'`}(element, praetorium) {} }`)
      const given = await draw(element, praetorium)
      is = typeof given === 'function' ? { end: given } : (given ?? {})
      if (over) finish()
    } catch (e) {
      if (!over) says('script', faultOf(plugin, e))
      console.error(e)
    }
  })()
  return {
    change() {
      try {
        is?.change?.()
      } catch (e) {
        says('script', faultOf(plugin, e))
        console.error(e)
      }
    },
    sees: (seen: boolean) => Praetorium.sees(praetorium, seen),
    end() {
      over = true
      places.delete(place)
      Praetorium.end(praetorium)
      finish()
      element.replaceChildren()
    },
  }
}
