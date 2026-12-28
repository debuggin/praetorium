// Auto: the cards of a board fill its room by themselves. The room is cut in two, side by side or one above the other, and
// each part again, until every card has one; so there is no hole and no overlap. The cards keep the order in which one
// reads them. Among all such cuts of the twelfths the one is taken in which the cards come nearest to the sizes their
// content is good in. (The known name for it is a slicing layout, as in ordered treemaps and tiling windows.)
import type { Card } from './boards.svelte.ts'
import { add, least, legal, type Shape, type Unit } from './grid.ts'

type Size = [width: number, height: number]
// In points. Those of the five cards are the ones they have on the two boards that were found good, one wide and one tall.
const list: Size[] = [[570, 700]]
const chart: Size[] = [[620, 370], [1050, 300]]
const good: Record<string, Size[]> = {
  waiting: [[620, 270], [1050, 300]], crew: list, queue: list, day: chart, load: [[620, 650], [1050, 450]],
  task: [[520, 300]], agent: [[520, 300]], memory: [[520, 300]], search: list, list, chart, graph: [[900, 650]],
  'chart:cpu': [[420, 260]], 'chart:memory': [[420, 260]], 'chart:gpu': [[420, 260]], 'list:code': [[900, 650]],
}
const wants = (source: string) => good[source] ?? good[source.split('?')[0]] ?? good[source.split(':')[0]] ?? list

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

type Cut = { cost: number; first: number; at: number; beside: boolean }
function cut(cards: Card[], unit: Unit): { cost: number; cards: Card[] } | null {
  const n = cards.length
  const [minW, minH] = least(unit)
  const known = new Map<number, Cut>()
  /** The best for the cards from `i` up to `j` in a room of so many twelfths. */
  function best(i: number, j: number, w: number, h: number): Cut {
    const key = ((i * 64 + j) * 13 + w) * 13 + h
    const had = known.get(key)
    if (had) return had
    let found: Cut = { cost: Infinity, first: 0, at: 0, beside: false }
    if (w >= minW && h >= minH) {
      if (j - i === 1) found.cost = off(cards[i].source, w * unit[0] - 12, h * unit[1] - 12)
      else for (let first = i + 1; first < j; first++) for (const beside of [true, false]) for (let at = 1; at < (beside ? w : h); at++) {
        const one = best(i, first, beside ? at : w, beside ? h : at).cost
        if (one >= found.cost) continue
        const cost = one + best(first, j, beside ? w - at : w, beside ? h : h - at).cost
        if (cost < found.cost) found = { cost, first, at, beside }
      }
    }
    known.set(key, found)
    return found
  }
  function lay(i: number, j: number, x: number, y: number, w: number, h: number): Card[] {
    if (j - i === 1) return [{ ...cards[i], x, y, w, h }]
    const { first, at, beside } = best(i, j, w, h)
    return beside ? [...lay(i, first, x, y, at, h), ...lay(first, j, x + at, y, w - at, h)]
      : [...lay(i, first, x, y, w, at), ...lay(first, j, x, y + at, w, h - at)]
  }
  const { cost } = best(0, n, 12, 12)
  return cost === Infinity ? null : { cost, cards: lay(0, n, 0, 0, 12, 12) }
}

/** The board laid out anew, or null when so many cards cannot be read in its room. One that is as good as can be stays as it
    is, so a second time changes nothing. */
export function auto(cards: Card[], unit: Unit): Card[] | null {
  const wide = unit[0] > unit[1]
  const [minW, minH] = least(unit)
  const full = legal(cards) && cards.reduce((all, { w, h }) => all + w * h, 0) === 144 && cards.every(({ w, h }) => w >= minW && h >= minH)
  let now = full ? { cost: cards.reduce((all, { source, w, h }) => all + off(source, w * unit[0] - 12, h * unit[1] - 12), 0), cards } : null
  while (cards.length) {
    const next = cut(read(now?.cards ?? cards, wide), unit)
    // Sums of the same numbers in another order differ in the last digits.
    if (!next || (now && next.cost > now.cost - 1e-9)) break
    // Where the new board can be read in two ways, the other one may have a better cut still.
    now = next
  }
  return now && cards.map(({ source }) => now!.cards.find((c) => c.source === source)!)
}

/** One card more: into a gap, or half of a large card, and where neither is left the board is laid out anew with it. */
export const added = (cards: Card[], source: string, size: Shape, unit: Unit) =>
  add(cards, source, size, unit) ?? auto([...cards, { source, x: 0, y: 12, w: 12, h: 1 }], unit)
