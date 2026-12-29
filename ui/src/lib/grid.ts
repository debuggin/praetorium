import type { Card } from './boards.svelte.ts'

export const titles: Record<string, string> = {
  waiting: 'Waiting for you', crew: 'Agents', queue: 'Next', day: 'Today', load: 'Utilisation',
  'list:loaded': 'Agent utilisation',
}
/** The cards by the names they have in an address of their own, as in `#/card/agents`. These never change. */
export const alone: Record<string, string> = { waiting: 'waiting', agents: 'crew', next: 'queue', today: 'day', utilisation: 'load', 'agent-utilisation': 'list:loaded' }

export function shape(width: number, height: number) {
  return width <= 680 ? 'narrow' : width >= 2 * height ? 'wide' : width >= height ? 'across' : 'tall'
}
export type Shape = ReturnType<typeof shape>

/** Twelfths in each direction. A board with no fixed places follows the shape of its window. */
export function preset(size: Shape): Card[] {
  const places = {
    wide: [[0,0,3,5], [3,0,3,12], [6,0,3,12], [0,5,3,7], [9,0,3,7], [9,7,3,5]],
    across: [[0,0,4,4], [4,0,4,8], [8,0,4,8], [0,4,4,4], [0,8,7,4], [7,8,5,4]],
    tall: [[0,0,12,2], [0,2,6,5], [6,2,6,5], [0,7,12,2], [0,9,6,3], [6,9,6,3]],
    narrow: [[0,0,12,2], [0,2,12,2], [0,4,12,2], [0,6,12,2], [0,8,12,2], [0,10,12,2]],
  }
  return places[size].map(([x,y,w,h], n) => ({ source: Object.keys(titles)[n], x, y, w, h }))
}

/** How wide the last column of a board is, and the one before it, told by where cards begin; 0 when there is only one. */
export function columns(all: { x: number; w: number }[]) {
  const last = all.reduce((most, { x }) => Math.max(most, x), 0)
  // Places on a page are counted in whole points, so two cards of one column may begin one apart.
  const others = all.filter(({ x }) => x < last - 1)
  const before = others.reduce((most, { x }) => Math.max(most, x), 0)
  const end = others.reduce((most, { x, w }) => (x + w <= last ? Math.max(most, x + w) : most), 0)
  return { last: all.reduce((most, { x, w }) => Math.max(most, x + w), 0) - last, before: others.length ? end - before : 0 }
}

export const fits = (a: Card, others: Card[]) => others.every((b) =>
  a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y)

/** The width and height of a twelfth of the board, with the gap beside it, in points. */
export type Unit = [width: number, height: number]
export const unitOf = (width: number, height: number): Unit => [(width + 12) / 12, (height + 12) / 12]

/** The least size of a card, in points and so on every screen the same: below it the names in a list are cut after a word or
    two, and a number and its graph no longer stand beside each other. */
export const LEAST = [250, 160]
export const least = (unit: Unit) => LEAST.map((points, n) => Math.min(12, Math.ceil((points + 12) / unit[n])))

/** Try the original size first, then smaller rectangles. Among equal areas, move the shortest distance. */
function nearest(card: Card, taken: Card[], unit: Unit) {
  let best: Card | null = null
  let score = Infinity
  const [minW, minH] = least(unit).map((n, k) => Math.min(n, k ? card.h : card.w))
  for (let w = card.w; w >= minW; w--) for (let h = card.h; h >= minH; h--) {
    const loss = (card.w * card.h - w * h) * 24
    if (loss >= score) continue
    for (let x = 0; x <= 12 - w; x++) for (let y = 0; y <= 12 - h; y++) {
      const cost = loss + Math.abs(x - card.x) + Math.abs(y - card.y)
      if (cost >= score) continue
      const here = { ...card, x, y, w, h }
      if (fits(here, taken)) {
        best = here
        score = cost
      }
    }
  }
  return best
}

// Where a card lands and how the others make room is one function of three things: how the board lay when the card was
// taken up, how far the card has been carried, and what one points at. The way there does not count, so the same place
// always gives the same board, and each of the others has one place for each place of the held card.

/** What is held: a card, or its lower right corner. `by` is how far it was carried, in twelfths, and `at` what one points
    at. The nearest place is meant as the eye sees it, and so in points. */
export type Held = { source: string; corner: boolean; by: [number, number]; at: [number, number]; unit: Unit }

export function land(cards: Card[], held: Held): Card[] {
  const card = cards.find((c) => c.source === held.source)!
  return (held.corner ? stretch : carry)(cards, card, held)
}

const legal = (cards: Card[]) =>
  cards.every((c, n) => c.x >= 0 && c.y >= 0 && c.x + c.w <= 12 && c.y + c.h <= 12 && fits(c, cards.slice(n + 1)))
const holds = (c: Card, [x, y]: [number, number]) => c.x <= x && x < c.x + c.w && c.y <= y && y < c.y + c.h

/** A card goes to the nearest place that has room for it: where the board is empty, or where the cards between slide over
    into the room it left. On a card that cannot slide, the two change places. Into a gap that is too small for it, it goes
    as large as the gap is. */
function carry(cards: Card[], card: Card, { by, at, unit }: Held): Card[] {
  const others = cards.filter((c) => c !== card)
  const put = (now: Card, change = (c: Card) => c) => cards.map((c) => (c === card ? now : change(c)))
  const [x, y] = [card.x + by[0], card.y + by[1]]
  const cell = at.map((v) => Math.min(11, Math.max(0, Math.floor(v)))) as [number, number]
  const far = (c: Card) => Math.hypot((c.x - x) * unit[0], (c.y - y) * unit[1])

  const slid = slides(cards, card)
  const on = others.find((c) => holds(c, cell))
  if (on && !slid.some(({ past }) => past === on)) {
    const { x, y, w, h } = card
    return put({ ...card, x: on.x, y: on.y, w: on.w, h: on.h }, (c) => (c === on ? { ...on, x, y, w, h } : c))
  }
  const places = [{ place: card, cards }, ...slid]
  for (let x = 0; x <= 12 - card.w; x++) for (let y = 0; y <= 12 - card.h; y++) {
    const place = { ...card, x, y }
    if (fits(place, others)) places.push({ place, cards: put(place) })
  }
  if (!on && !places.some(({ place }) => holds(place, cell))) {
    const gap = largest(card, others, cell, far, unit)
    if (gap) return put(gap)
  }
  return places.reduce((best, one) => (far(one.place) < far(best.place) ? one : best)).cards
}

/** The card goes past another in its own row or column, to where that one ends, and what lay between moves back by the
    room the card took. All keep their size. */
function slides(cards: Card[], card: Card) {
  const found: { past: Card; place: Card; cards: Card[] }[] = []
  for (const [a, long, b, wide] of [['x', 'w', 'y', 'h'], ['y', 'h', 'x', 'w']] as const) {
    const end = card[a] + card[long]
    const inRow = cards.filter((c) => c !== card && c[b] < card[b] + card[wide] && c[b] + c[wide] > card[b])
    for (const past of inRow) {
      if (past[b] < card[b] || past[b] + past[wide] > card[b] + card[wide]) continue
      const after = past[a] >= end
      const until = after ? past[a] + past[long] : past[a]
      const between = inRow.filter((c) => (after ? c[a] >= end && c[a] < until : c[a] < card[a] && c[a] + c[long] > until))
      const place = { ...card, [a]: after ? until - card[long] : until }
      const next = cards.map((c) => (c === card ? place : between.includes(c) ? { ...c, [a]: c[a] + (after ? -card[long] : card[long]) } : c))
      if (legal(next)) found.push({ past, place, cards: next })
    }
  }
  return found
}

function largest(card: Card, others: Card[], [cx, cy]: [number, number], far: (c: Card) => number, unit: Unit) {
  let best: Card | null = null
  const area = (c: Card) => c.w * c.h
  const [minW, minH] = least(unit)
  for (let w = card.w; w >= Math.min(card.w, minW); w--) for (let h = card.h; h >= Math.min(card.h, minH); h--)
    for (let x = Math.max(0, cx - w + 1); x <= Math.min(cx, 12 - w); x++) for (let y = Math.max(0, cy - h + 1); y <= Math.min(cy, 12 - h); y++) {
      const here = { ...card, x, y, w, h }
      if (best && (area(here) < area(best) || (area(here) === area(best) && far(here) >= far(best)))) continue
      if (fits(here, others)) best = here
    }
  return best
}

/** The corner goes to the nearest place at which everything still fits. What it meets moves on into the room behind it,
    and gets smaller where there is none. */
function stretch(cards: Card[], card: Card, { by, unit }: Held): Card[] {
  const [minW, minH] = least(unit)
  const others = cards.filter((c) => c !== card)
  function yielded(c: Card, now: Card): Card | null {
    if (fits(c, [now])) return c
    let best: Card | null = null
    for (const [a, long, b, wide, min] of [['x', 'w', 'y', 'h', minW], ['y', 'h', 'x', 'w', minH]] as const) {
      if (c[a] < card[a] + card[long]) continue
      const from = now[a] + now[long]
      const behind = others.filter((o) => o !== c && o[a] >= c[a] + c[long] && o[b] < c[b] + c[wide] && o[b] + o[wide] > c[b])
      const room = Math.min(c[long], Math.min(12, ...behind.map((o) => o[a])) - from)
      if (room >= Math.min(c[long], min) && (!best || room * c[wide] > best.w * best.h)) best = { ...c, [a]: from, [long]: room }
    }
    return best
  }
  let best = cards
  let near = Math.hypot(by[0] * unit[0], by[1] * unit[1])
  for (let w = Math.min(card.w, minW); w <= 12 - card.x; w++) for (let h = Math.min(card.h, minH); h <= 12 - card.y; h++) {
    const off = Math.hypot((w - card.w - by[0]) * unit[0], (h - card.h - by[1]) * unit[1])
    if (off >= near) continue
    const now = { ...card, w, h }
    const next = cards.map((c) => (c === card ? now : yielded(c, now)))
    if (next.every((c) => c !== null) && legal(next)) [best, near] = [next, off]
  }
  return best
}

export const same = (a: Card[], b: Card[]) =>
  a.length === b.length && a.every((c, n) => c.source === b[n].source && c.x === b[n].x && c.y === b[n].y && c.w === b[n].w && c.h === b[n].h)

/** By key: carried on in one direction until it lands somewhere else, the same way back. Null when nothing more comes. */
export function onward(cards: Card[], held: Held, [dx, dy]: [number, number]) {
  const now = land(cards, held)
  for (let n = 1; n <= 12; n++) {
    const next = { ...held, by: [held.by[0] + n * dx, held.by[1] + n * dy] as [number, number], at: [held.at[0] + n * dx, held.at[1] + n * dy] as [number, number] }
    const landed = land(cards, next)
    if (!same(landed, now)) return { held: next, cards: landed }
  }
  return null
}

export function add(cards: Card[], source: string, size: Shape, unit: Unit): Card[] | null {
  if (cards.some((c) => c.source === source)) return cards
  const [minW, minH] = least(unit)
  const card = { source, x: 0, y: 0, w: size === 'wide' ? 3 : size === 'narrow' ? 12 : 6, h: size === 'wide' ? 6 : 3 }
  const gap = nearest(card, cards, unit)
  if (gap) return [...cards, gap]
  // With no gap, divide the largest card that has room for two.
  for (const c of cards.toSorted((a, b) => b.w * b.h - a.w * a.h)) {
    const below = Math.floor(c.h / 2)
    const beside = Math.floor(c.w / 2)
    if (below >= minH) return [...cards.map((o) => (o === c ? { ...c, h: c.h - below } : o)), { source, w: c.w, h: below, x: c.x, y: c.y + c.h - below }]
    if (beside >= minW) return [...cards.map((o) => (o === c ? { ...c, w: c.w - beside } : o)), { source, w: beside, h: c.h, x: c.x + c.w - beside, y: c.y }]
  }
  return null
}
