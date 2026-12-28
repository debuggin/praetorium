import type { Card } from './boards.svelte.ts'

export const titles: Record<string, string> = {
  waiting: 'Waiting for you', crew: 'Agents', queue: 'Next', day: 'Today', load: 'Utilisation',
}
export function shape(width: number, height: number) {
  return width <= 680 ? 'narrow' : width >= 2 * height ? 'wide' : width >= height ? 'across' : 'tall'
}
export type Shape = ReturnType<typeof shape>

/** Twelfths in each direction. A board with no fixed places follows the shape of its window. */
export function preset(size: Shape): Card[] {
  const places = {
    wide: [[0,0,3,5], [3,0,3,12], [6,0,3,12], [0,5,3,7], [9,0,3,12]],
    across: [[0,0,4,4], [4,0,4,8], [8,0,4,8], [0,4,4,4], [0,8,12,4]],
    tall: [[0,0,12,2], [0,2,6,5], [6,2,6,5], [0,7,12,2], [0,9,12,3]],
    narrow: [[0,0,12,2], [0,2,12,3], [0,5,12,2], [0,7,12,2], [0,9,12,3]],
  }
  return places[size].map(([x,y,w,h], n) => ({ source: Object.keys(titles)[n], x, y, w, h }))
}

export const fits = (a: Card, others: Card[]) => others.every((b) =>
  a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y)

/** Try the original size first, then smaller rectangles. Among equal areas, move the shortest distance. */
function nearest(card: Card, taken: Card[], size: Shape) {
  let best: Card | null = null
  let score = Infinity
  const minW = Math.min(card.w, size === 'wide' ? 2 : size === 'narrow' ? 6 : 3)
  const minH = Math.min(card.h, size === 'wide' ? 4 : 2)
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

/** Hold the chosen rectangle still. Only neighbours in its way need new places. */
export function place(cards: Card[], chosen: Card, size: Shape): Card[] | null {
  const others = cards.filter((c) => c.source !== chosen.source)
  const taken = [chosen, ...others.filter((c) => fits(c, [chosen]))]
  for (const card of others) {
    if (taken.includes(card)) continue
    const room = nearest(card, taken, size)
    if (!room) return null
    taken.push(room)
  }
  const order = cards.includes(chosen) || others.length < cards.length ? cards : [...cards, chosen]
  return order.map(({ source }) => taken.find((c) => c.source === source)!)
}

export function shift(card: Card, dx: number, dy: number, resize: boolean, size: Shape): Card {
  const w = resize ? Math.min(12, Math.max(size === 'wide' ? 2 : size === 'narrow' ? 6 : 3, card.w + dx)) : card.w
  const h = resize ? Math.min(12, Math.max(size === 'wide' ? 4 : 2, card.h + dy)) : card.h
  const x = Math.min(12 - w, Math.max(0, card.x + (resize ? 0 : dx)))
  const y = Math.min(12 - h, Math.max(0, card.y + (resize ? 0 : dy)))
  return { ...card, x, y, w, h }
}

export function add(cards: Card[], source: string, size: Shape): Card[] | null {
  if (cards.some((c) => c.source === source)) return cards
  const card = { source, x: 0, y: 0, w: size === 'wide' ? 3 : size === 'narrow' ? 12 : 6, h: size === 'wide' ? 6 : 3 }
  const gap = nearest(card, cards, size)
  if (gap) return [...cards, gap]
  // With no gap, divide the largest card that has room for two.
  for (const c of cards.toSorted((a, b) => b.w * b.h - a.w * a.h)) {
    const below = Math.floor(c.h / 2)
    const beside = Math.floor(c.w / 2)
    if (below >= (size === 'wide' ? 4 : 2))
      return place(cards, { source, w: c.w, h: below, x: c.x, y: c.y + c.h - below }, size)
    if (beside >= (size === 'wide' ? 2 : size === 'narrow' ? 6 : 3))
      return place(cards, { source, w: beside, h: c.h, x: c.x + c.w - beside, y: c.y }, size)
  }
  return null
}
