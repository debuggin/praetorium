import { tick } from 'svelte'
import { added, pressed } from './auto.ts'
import { alone, land, onward, preset, same, shape, titles, unitOf, type Held, type Shape, type Unit } from './grid.ts'
import { glide, type Box } from './move.ts'
import { api, data, get, turns } from './data.svelte.ts'
import { isPlugin, plugins, read as readPart, sourceOf } from './plugins.svelte.ts'
import { roomOn, type Screen } from './screens.ts'
import { ownWindow, route, to, wordsOf } from './route.svelte.ts'
import { visits } from './store.ts'

export type Card = { source: string; x: number; y: number; w: number; h: number }
export type Board = { id: string; name: string; cards: Card[] | null; shelf: string[]; /** The pages of plugins beside the cards. */ pages?: string[]; screen?: Screen | null }
type File = { boards: Board[]; command?: string }
export const local = document.documentElement.hasAttribute('data-local') || ['127.0.0.1', '[::1]', 'localhost'].includes(location.hostname)
export const widgetOrigin = document.documentElement.dataset.origin ?? location.origin
/** While a board is arranged for a screen, it lies in a frame of praetorium that has the size of that screen (parts/Outline).
    The page in that frame knows itself by the frame's name. */
export const OUTLINE = 'praetorium.outline'
export const outlined = window.name === OUTLINE && parent !== window
export const address = (id: string) => to('board/' + id)
export const fresh = (name: string): Board => ({
  id: Array.from(crypto.getRandomValues(new Uint8Array(8)), (n) => n.toString(16).padStart(2, '0')).join(''),
  name: name.trim(), cards: null, shelf: [],
})

function shapeFor({ id, screen }: Board): Shape {
  if (screen) return shape(...roomOn(screen))
  const last = visits.getItem('board.shape.' + id)
  if (last === 'wide' || last === 'across' || last === 'narrow' || last === 'tall') return last
  return shape(...roomOn(here()))
}

/** This window as a screen, less the bar where it has one. */
const here = (): Screen => ({ name: '', width: innerWidth, height: innerHeight - (ownWindow ? 0 : 52) })
/** The room a board has on its screen, or in this window. */
const unitFor = ({ screen, cards }: Pick<Board, 'screen' | 'cards'>) => unitOf(...roomOn(screen ?? here(), cards?.length))

export function filtered(view: string, extra: Record<string, string> = {}) {
  const { way, whole, board, ...filter } = Object.fromEntries(route.now.words)
  return 'list:' + to(view, { ...filter, ...extra }).slice(2)
}

/** The widget of a plugin that an address asks for: `#/card/plugin/telemetry/metric?metric=cpu`. */
function cardAt({ view, words }: typeof route.now) {
  const { plugin, name } = readPart(view.slice('card/plugin/'.length))
  return sourceOf(plugin, name, wordsOf(words))
}
/** And the address of one. */
export const cardAddress = (source: string) => '#/card/' + source.replace(':', '/')

class Boards {
  all = $state.raw<Board[]>([])
  shape: Shape = $state('wide')
  unit: Unit = $state.raw([1, 1])
  draft = $state.raw<Board | null>(null)
  original: Board | null = null
  /** What is in the hand: its place and the cards as they were when it was taken up, the cards as they would lie now, and
      where the hand has it, counted from its place. */
  grip = $state.raw<{ source: string; corner: boolean; from: Card; before: Card[]; now: Card[]; box: Box } | null>(null)
  /** What the arrow keys have moved since the keyboard came to it. */
  keyed: { before: Card[]; held: Held } | null = null
  warning = $state('')
  /** The lines of the cards, counted from the edges of the page, and how wide what lies over them is (parts/Panel). */
  lines = $state.raw({ top: 0, right: 0, bottom: 0, room: 0, scale: 1, wide: 0 })
  pin = $state('')
  pinned = $state('')
  #notice = 0

  async put(board: Board, make = false) {
    const size = shapeFor(board)
    const now = board.cards ?? preset(size)
    const cards = added(now, this.pin, size, unitFor({ ...board, cards: now }))
    if (!cards) throw new Error('No room on this board. Make a card smaller or take one off.')
    await this.save(make ? null : board, { ...board, cards, shelf: board.shelf.filter((s) => s !== this.pin) })
    this.pin = ''
    this.pinned = board.name
    clearTimeout(this.#notice)
    this.#notice = window.setTimeout(() => (this.pinned = ''), 2200)
  }

  arrange() {
    if (!this.current) return
    this.original = this.current
    const draft = { ...this.current, cards: this.cards }
    glide(() => (this.draft = draft))
  }

  /** The boards of the page around the outline, for the page in it; and those in it, for the page around. The page in it
      arranges, and the one around has its buttons, keeps and saves. */
  over: Boards | null = null
  below = $state.raw<Boards | null>(null)
  /** How much larger than usual the handles are drawn. */
  grow = $state(1)

  /** Chooses the screen to lay the board out for; null is this window. */
  lay(screen: Screen | null) {
    // What was said of the size before is said in the outline as well.
    this.warning = ''
    if (this.below) this.below.warning = ''
    if (this.draft) this.draft = { ...this.draft, screen }
  }

  /** In the outline: takes over the arrangement of the page around it. */
  lie(over: Boards) {
    this.over = over
    const own = this.shape
    this.shape = over.shape
    this.draft = over.draft
    this.#takes(own)
  }

  /** The room for the board. A ready arrangement that nobody has touched changes to the one for it. */
  measured(width: number, height: number) {
    this.unit = unitOf(width, height)
    this.#takes(shape(width, height))
  }

  #takes(shape: Shape) {
    const was = this.shape
    this.shape = shape
    if (this.draft?.cards && shape !== was && !this.grip && same(this.draft.cards, preset(was))) this.draft = { ...this.draft, cards: preset(shape) }
    this.#tell()
  }

  #tell() {
    const { over } = this
    if (!over?.draft || !this.draft) return
    over.shape = this.shape
    over.unit = this.unit
    over.warning = this.warning
    over.draft = { ...over.draft, cards: this.draft.cards, shelf: this.draft.shelf }
  }

  /** Whether arranging has changed anything that is not kept yet. */
  get changed() {
    const { draft, original } = this
    if (!draft || !original) return false
    const { name, width, height } = draft.screen ?? {}
    const was = original.screen
    const pages = (board: Board) => (board.pages ?? []).join()
    return name !== was?.name || width !== was?.width || height !== was?.height || pages(draft) !== pages(original) || !same(this.cards, original.cards ?? preset(this.shape))
  }
  /** One is leaving with something changed, and is asked; `go` leads on from there. */
  leaving = $state.raw<{ go?: () => void } | null>(null)
  /** Ends arranging, but asks first when something would be lost. */
  leave(go?: () => void): void {
    if (this.over) return this.over.leave(go)
    if (this.changed) this.leaving = { go }
    else this.cancel()
  }

  /** One has gone from the board. */
  end() {
    this.original = this.draft = this.grip = this.keyed = this.leaving = null
    this.warning = ''
  }

  cancel(): void {
    if (this.over) return this.over.cancel()
    this.warning = ''
    this.leaving = null
    this.original = null
    this.grip = this.keyed = null
    glide(() => (this.draft = null))
  }

  async done() {
    try {
      await this.save(this.original, this.draft)
      this.cancel()
      return true
    } catch (e) {
      this.warning = (e as Error).message
      return false
    }
  }

  change(cards: Card[] | null) {
    if (!this.draft) return
    if (!cards) {
      this.warning = 'No room here. Make a card smaller or take one off.'
      this.#tell()
      return
    }
    this.warning = ''
    this.grip = this.keyed = null
    const shelf = [...new Set([...this.draft.shelf, ...this.cards.map((c) => c.source)])]
      .filter((s) => !titles[s] && !cards.some((c) => c.source === s) && this.#comesBack(s))
    const draft = { ...this.draft, cards, shelf }
    glide(() => (this.draft = draft))
    this.#tell()
  }

  /** Whether a card that was taken off is kept to be added again. Of a plugin only one for which something was chosen: the
      others are offered anyway, and one whose plugin is gone is of no use. */
  #comesBack(source: string) {
    return !isPlugin(source) || (source.includes('?') && plugins.cards.includes(source.split('?')[0]))
  }

  /** Something was chosen in a card, and it is another one in the same place. */
  async turnInto(source: string, next: string) {
    const board = this.current
    if (!board || source === next) return
    if (this.cards.some((card) => card.source === next)) throw new Error('This board has such a card already.')
    this.turning = true
    try {
      await this.save(board, { ...board, cards: this.cards.map((card) => (card.source === source ? { ...card, source: next } : card)) })
      await tick()
    } finally {
      this.turning = false
    }
  }
  turning = false

  /** Take up a card, or its corner. `box` is where it is seen at that moment, counted from its place, which it may be on its way to. */
  take(source: string, corner: boolean, box: Box) {
    if (!this.draft) return
    this.keyed = null
    const cards = this.cards
    glide(() => (this.grip = { source, corner, from: cards.find((c) => c.source === source)!, before: cards, now: cards, box }), source)
  }

  /** It is where the hand is; the others go where they belong once it would land elsewhere. */
  carry(box: Box, held: Omit<Held, 'source' | 'corner'>) {
    const grip = this.grip
    if (!grip) return
    const now = land(grip.before, { source: grip.source, corner: grip.corner, ...held })
    if (same(now, grip.now)) this.grip = { ...grip, box }
    else glide(() => (this.grip = { ...grip, box, now }), grip.source)
  }

  drop() {
    if (this.grip) this.change(this.grip.now)
  }

  /** One step by key. The steps of one card count from where it lay when the first was made, as those of a drag do. */
  step(source: string, corner: boolean, by: [number, number]) {
    const { unit } = this
    const card = this.cards.find((c) => c.source === source)!
    const from = this.keyed ?? {
      before: this.cards,
      held: { source, corner, by: [0, 0], at: [card.x + card.w / 2, card.y + card.h / 2], unit } satisfies Held,
    }
    const next = onward(from.before, from.held, by)
    if (!next) return
    this.change(next.cards)
    this.keyed = { before: from.before, held: next.held }
  }

  /** Puts back what is held, by hand or by key, and says whether there was anything. */
  letGo() {
    const before = this.grip?.before ?? this.keyed?.before
    if (before) this.change(before)
    return !!before
  }

  add(source: string): void {
    if (this.below) return this.below.add(source)
    this.change(added(this.cards, source, this.shape, this.unit))
  }

  /** Chooses the pages beside the cards, in their order. */
  choose(pages: string[]) {
    if (this.draft) this.draft = { ...this.draft, pages }
  }

  /** What the next press of Auto gives. */
  get nextAuto() {
    return this.draft?.cards && pressed(this.draft.cards, this.unit)?.gives
  }

  /** The cards take places and sizes by themselves, so that they fill the board: by content, and pressed again all alike. */
  auto(): void {
    if (this.below) return this.below.auto()
    const next = pressed(this.cards, this.unit)
    if (next) return this.change(next.cards)
    const { screen } = (this.over ?? this).draft ?? {}
    this.warning = `These ${this.cards.length} cards cannot all be read ${screen ? 'on ' + screen.name : 'in this window'}. Take some off or choose a larger size.`
    this.#tell()
  }
  /** What opens a board from a command line, with {id} where its id belongs. Only this machine is told. */
  command = $state('')
  ready = $state(false)
  error = $state('')
  saving = $state(false)
  id = $derived(/^(?:board|widget)\/([^/]*)/.exec(route.view)?.[1] ?? '')
  /** The address of the board itself, whichever of its pages one sees: `board/d3/plugin/telemetry/live` is one of `board/d3`. */
  base = $derived(/^(?:board|widget)\/[^/]*/.exec(route.view)?.[0] ?? route.view)
  current = $derived(this.all.find((b) => b.id === this.id))
  /** The card that an address asks for by itself; empty when there is none of that name. */
  alone = $derived(!route.view.startsWith('card/') ? null : route.view.startsWith('card/plugin/') ? cardAt(route.now) : (alone[route.view.slice(5)] ?? ''))
  /** Whether nothing of praetorium stands around the board, or the card: so it fills a widget. */
  bare = $derived(this.alone !== null || route.view === 'widget' || route.view.startsWith('widget/'))
  cards = $derived(this.alone !== null ? (this.alone ? [{ source: this.alone, x: 0, y: 0, w: 12, h: 12 }] : []) : this.grip?.now ?? this.draft?.cards ?? this.current?.cards ?? preset(this.shape))

  /** What one swipes to from the cards. */
  pages = $derived(outlined || !this.id ? [] : (this.current?.pages ?? []))
  /** The page that is seen: 0 are the cards. While they are arranged there is no other. */
  at = $derived(this.draft ? 0 : this.pages.findIndex((page) => this.view(page) === route.view) + 1)
  /** The page that a finger is drawing in. */
  toward = $state<number | null>(null)
  /** Whether any of a page is in sight. Only then it asks for something. */
  sees(n: number) {
    return n === this.at || n === this.toward
  }
  /** Its address, without words. */
  view(page: string) {
    return `${this.base}/${page.replace(':', '/')}`
  }
  /** What was chosen on each page, as it was left. The browser keeps it over the visits. */
  #chosen = $state.raw<Record<string, Record<string, string>>>(JSON.parse(visits.getItem('board.pages') ?? '{}'))
  /** The words of a page, also of one that is not seen. */
  words(page: string): Record<string, string> {
    return this.view(page) === route.view ? wordsOf(route.now.words) : (this.#chosen[`${this.id} ${page}`] ?? {})
  }
  say(page: string, words: Record<string, string>, step: boolean) {
    if (this.view(page) === route.view) route.set(words, step)
    else this.keep(page, { ...this.words(page), ...words })
  }
  keep(page: string, words: Record<string, string>) {
    const own = Object.fromEntries(Object.entries(words).filter(([, value]) => value))
    this.#chosen = { ...this.#chosen, [`${this.id} ${page}`]: own }
    visits.setItem('board.pages', JSON.stringify(this.#chosen))
  }
  /** Goes to a page, without what is open over this one. */
  turn(n: number) {
    const page = this.pages[n - 1]
    route.go(page ? to(this.view(page), this.words(page)) : to(this.base))
  }

  #turn = turns()

  async read() {
    const counts = this.#turn()
    try {
      const file = await get<File>('boards')
      if (!counts()) return
      this.all = file.boards
      this.command = file.command ?? ''
      this.ready = true
      this.error = ''
    } catch (error) {
      if (counts()) this.error = (error as Error).message
    }
  }

  async save(was: Board | null, board: Board | null) {
    this.saving = true
    const counts = this.#turn()
    try {
      const result = await fetch(api('boards/change'), {
        method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ was, board }),
      })
      const file = await result.json()
      if (!result.ok) throw new Error(file.error || 'Cannot save boards.toml.')
      if (!counts()) return
      this.all = file.boards
      this.error = ''
      this.ready = true
    } finally {
      this.saving = false
    }
  }
}
export const boards = new Boards()
if (outlined) Object.assign(window, { praetorium: boards })

/** Reads the boards where one is seen or chosen, and again when one was changed. */
export function followBoards() {
  $effect(() => {
    if (route.view === 'board' || boards.id || boards.bare || route.board || boards.pin) {
      void data.boards
      void boards.read()
    }
  })
}

/** Dragging a window between monitors need not resize it. Save on leaving it as well. */
export function rememberScreen(id: string) {
  if (!id || !local || !ownWindow) return
  let timer: number
  let last = ''
  function save() {
    clearTimeout(timer)
    const body = JSON.stringify({ id, left: screenX, top: screenY, width: outerWidth, height: outerHeight })
    if (last === body || !outerWidth || !outerHeight) return
    last = body
    void fetch(api('boards/screen'), { method: 'POST', headers: { 'content-type': 'application/json' }, body, keepalive: true })
      .catch(() => (last = ''))
  }
  const later = () => { clearTimeout(timer); timer = window.setTimeout(save, 500) }
  addEventListener('resize', later)
  addEventListener('blur', save)
  addEventListener('pagehide', save)
  return () => {
    save()
    removeEventListener('resize', later)
    removeEventListener('blur', save)
    removeEventListener('pagehide', save)
  }
}
