// Auto: the cards of a board fill its room by themselves. The room is cut in two, side by side or one above the other, and
// each part again, until every card has one; so there is no hole and no overlap. The cards keep the order in which one
// reads them. Among all such cuts of the twelfths the one is taken in which the cards come nearest to the sizes their
// content is good in. (The known name for it is a slicing layout, as in ordered treemaps and tiling windows.)
import type { Card } from './boards.svelte.ts'
import { add, least, same, type Shape, type Unit } from './grid.ts'

type Size = [width: number, height: number]
// In points. Those of the ready cards are the ones they have on the two boards that were found good, one wide and one tall.
const list: Size[] = [[570, 700]]
const chart: Size[] = [[620, 370], [1050, 300]]
const good: Record<string, Size[]> = {
  waiting: [[620, 270], [1050, 300]], crew: list, queue: list, day: chart, load: [[620, 380], [1050, 300]], 'list:loaded': [[620, 270], [520, 440]],
  task: [[520, 300]], agent: [[520, 300]], memory: [[520, 300]], search: list, list, chart, graph: [[900, 650]],
  'chart:cpu': [[420, 260]], 'chart:memory': [[420, 260]], 'chart:gpu': [[420, 260]], 'list:code': [[900, 650]],
}
/** Those that a plugin names for its cards, by the card without its words. */
export const own = new Map<string, Size[]>()
const wants = (source: string) => own.get(source.split('?')[0]) ?? good[source] ?? good[source.split('?')[0]] ?? good[source.split(':')[0]] ?? list

/** How far a size is from the good one: in proportion, so that twice as large counts as half as large does, and squared, so
    that no single card pays for all others. */
const off = (source: string, w: number, h: number) =>
  Math.min(...wants(source).map(([gw, gh]) => Math.log(w / gw) ** 2 + Math.log(h / gh) ** 2))

/** The cards as one reads them: along the cuts that go through the whole board, and in each part the same way. */
export function read(cards: Card[], wide: boolean): Card[] {
  if (cards.length < 2) return cards
  for (const [a, long] of wide ? [['x', 'w'], ['y', 'h']] as const : [['y', 'h'], ['x', 'w']] as const) {
    for (let at = 1; at <= 12; at++) {
      const before = cards.filter((c) => c[a] + c[long] <= at)
      const after = cards.filter((c) => c[a] >= at)
      if (before.length && after.length && before.length + after.length === cards.length) return [...read(before, wide), ...read(after, wide)]
    }
  }
  return cards.toSorted((p, q) => (wide ? p.x - q.x || p.y - q.y : p.y - q.y || p.x - q.x))
}

/** What a search for the best cut goes by: what a card costs in a room of so many twelfths, and whether so many cards may
    have so many cells of the board together. */
type Aim = { cost: (source: string, w: number, h: number) => number; shares?: (count: number, cells: number) => boolean }
type Cut = { cost: number; first: number; at: number; beside: boolean }
function cut(cards: Card[], unit: Unit, { cost: costs, shares = () => true }: Aim): Card[] | null {
  const n = cards.length
  const [minW, minH] = least(unit)
  const known: Cut[] = []
  const none: Cut = { cost: Infinity, first: 0, at: 0, beside: false }
  /** The best for the cards from `i` up to `j` in a room of so many twelfths. */
  function best(i: number, j: number, w: number, h: number): Cut {
    // Room that is too small for so many is not looked into.
    if (w < minW || h < minH || w * h < (j - i) * minW * minH || !shares(j - i, w * h)) return none
    const key = ((i * (n + 1) + j) * 13 + w) * 13 + h
    if (known[key]) return known[key]
    let found = none
    if (j - i === 1) found = { ...none, cost: costs(cards[i].source, w, h) }
    else {
      for (let first = i + 1; first < j; first++) for (const beside of [true, false]) for (let at = 1; at < (beside ? w : h); at++) {
        const one = best(i, first, beside ? at : w, beside ? h : at).cost
        if (one >= found.cost) continue
        const cost = one + best(first, j, beside ? w - at : w, beside ? h : h - at).cost
        if (cost < found.cost) found = { cost, first, at, beside }
      }
    }
    return (known[key] = found)
  }
  function lay(i: number, j: number, x: number, y: number, w: number, h: number): Card[] {
    if (j - i === 1) return [{ ...cards[i], x, y, w, h }]
    const { first, at, beside } = best(i, j, w, h)
    return beside ? [...lay(i, first, x, y, at, h), ...lay(first, j, x + at, y, w - at, h)]
      : [...lay(i, first, x, y, w, at), ...lay(first, j, x, y + at, w, h - at)]
  }
  if (!n) return []
  return best(0, n, 12, 12).cost === Infinity ? null : lay(0, n, 0, 0, 12, 12)
}

/** The board laid out by what the cards hold, or null when so many cannot be read in its room. Where a board can be read in
    two ways, the other one may have a better cut still, so it is read and cut again until an order comes back. From there on
    the cuts are all as good, and one of them is always taken: so only the order counts, and a second time changes nothing.
    Cards that want the same size are alike for this, and take the places of their kind in the order in which they were. */
export function auto(cards: Card[], unit: Unit): Card[] | null {
  const wide = unit[0] > unit[1]
  const cost = (source: string, w: number, h: number) => off(source, w * unit[0] - 12, h * unit[1] - 12)
  const kind = ({ source }: Card) => String(wants(source))
  const name = (order: Card[]) => order.map(kind).join(' ')
  const been = new Map<string, Card[]>()
  const now = read(cards, wide)
  let order = now
  while (!been.has(name(order))) {
    const found = cut(order, unit, { cost })
    if (!found) return null
    been.set(name(order), (order = read(found, wide)))
  }
  const all = [...been.keys()]
  const [first] = all.slice(all.indexOf(name(order))).sort()
  const waiting = Map.groupBy(now, kind)
  const laid = new Map(been.get(first)!.map((place) => [waiting.get(kind(place))!.shift()!, place]))
  return cards.map((card) => { const { x, y, w, h } = laid.get(card)!; return { ...card, x, y, w, h } })
}

/** Every number of cells a card can have. */
const areas = [...new Set(Array.from({ length: 144 }, (_, n) => (1 + (n % 12)) * (1 + Math.floor(n / 12))))].sort((a, b) => a - b)

/** All cards the same size: the largest has as little more of the board than the smallest as the twelfths allow, and of all
    such cuts the one is taken in which the cards are nearest to square. Null when so many cards cannot be read. */
export function equal(cards: Card[], unit: Unit): Card[] | null {
  const wide = unit[0] > unit[1]
  const mean = 144 / cards.length
  const spreads = areas.filter((low) => low <= mean).flatMap((low) => areas.filter((high) => high >= mean).map((high) => [low, high]))
    .sort(([a, b], [c, d]) => b / a - d / c)
  for (const [low, high] of spreads) {
    const found = cut(cards, unit, {
      cost: (_, w, h) => Math.log((w * unit[0] - 12) / (h * unit[1] - 12)) ** 2,
      shares: (count, cells) => cells >= count * low && cells <= count * high,
    })
    if (!found) continue
    // Any card may have any of these places, so they are read in the same order as before.
    const places = read(found, wide)
    const order = read(cards, wide)
    return cards.map((card) => { const { x, y, w, h } = places[order.indexOf(card)]; return { ...card, x, y, w, h } })
  }
  return null
}

/** What pressing Auto gives: the layout by content, and where the board has that already, the same size for all. */
export function pressed(cards: Card[], unit: Unit): { cards: Card[]; gives: 'content' | 'equal' | 'nothing' } | null {
  const own = auto(cards, unit)
  if (!own) return null
  if (!same(own, cards)) return { cards: own, gives: 'content' }
  const even = equal(cards, unit)!
  return { cards: even, gives: same(even, cards) ? 'nothing' : 'equal' }
}

/** One card more: into a gap, or half of a large card, and where neither is left the board is laid out anew with it. */
export const added = (cards: Card[], source: string, size: Shape, unit: Unit) =>
  add(cards, source, size, unit) ?? auto([...cards, { source, x: 0, y: 12, w: 12, h: 1 }], unit)
