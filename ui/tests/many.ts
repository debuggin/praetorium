// A harbour of the size of real work: 1,400 items in 40 epics, some hundreds of them open, in chains and wide fans, with
// titles as long as people write them. The same every time.
const PARTS = ['ticket office', 'northern pier', 'car ferry', 'timetable', 'lighthouse', 'repair dock', 'fish market', 'harbour tower', 'winter storage', 'sailing school']
const DOES = ['Print the crossings of the day on the board', 'Take the money back when a crossing is cancelled', 'Show how many places are left on each deck', 'Mend the gutter before the winter storms begin', 'Say aloud which pier a ferry leaves from', 'Count the cars that still wait at the barrier', 'Keep the lamp burning when the mains fail', 'Let a group of ten book one deck together', 'Paint the numbers on the bollards again', 'Tell the pilot which berth is free']
const WHY = ['so that nobody has to ask at the counter', 'also when the sea is rough', 'and test it with the timetable of last summer', 'for those who cannot read small signs', 'without closing the pier to visitors', '']
export type ManyItem = { id: string; project: string; kind: string; state: string; priority: number; title: string; holder: string | null; waits: string[]; place: string | null; needs: string[]; memories: string[]; created: number; states: [number, string][] }

export function many(now: number, count = 1400) {
  let seed = 7
  const random = () => ((seed = (seed * 16807) % 2147483647) - 1) / 2147483646
  const pick = <T>(all: T[]) => all[Math.floor(random() * all.length)]
  const HOUR = 3_600_000
  const letters = 'abcdefghjkmnpqrstvwxyz0123456789'
  const id = (n: number) => `p-${Array.from({ length: 5 }, (_, k) => letters[Math.floor((n * 7919 + 1) / 32 ** k) % 32]).join('')}`
  const items: ManyItem[] = []
  const make = (kind: string, title: string, state: string, place: string | null, needs: string[]) => {
    const at = now - (count - items.length) * 0.6 * HOUR
    const one: ManyItem = { id: id(items.length + 40), project: 'harbour', kind, state, priority: Math.floor(random() * 5), title, holder: state === 'claimed' ? 'claude-code/claude-opus-5-6/0a1b2c3d-0000-4000-8000-000000000001 since 2026-12-28 08:00' : null, waits: [], place, needs, memories: [], created: at, states: [[at, 'open'], ...(state === 'open' ? [] : [[at + 5 * HOUR, state] as [number, string]])] }
    items.push(one)
    return one
  }
  const epics = Array.from({ length: 40 }, (_, n) => make('epic', `The ${PARTS[n % 10]} ${['is ready for spring', 'works at night', 'needs one person less', 'can be used by everybody'][Math.floor(n / 10)]}`, 'open', null, []))
  const title = () => [pick(DOES), pick(WHY)].filter(Boolean).join(' ')
  // What is done already, in short rows.
  while (items.length < count - 390) {
    const place = pick(epics).id
    let before: string[] = []
    for (let n = 0, long = 1 + Math.floor(random() * 5); n < long; n++) before = [make(random() < 0.2 ? 'bug' : 'task', title(), random() < 0.92 ? 'completed' : 'closed', place, before).id]
  }
  const done = items.filter((item) => item.state === 'completed').map((item) => item.id)
  const open: ManyItem[] = []
  const add = (needs: string[], state = 'open', place = pick(epics).id) => {
    const one = make(random() < 0.2 ? 'bug' : random() < 0.1 ? 'research' : 'task', title(), state, place, needs)
    open.push(one)
    return one
  }
  // Long chains, some of them meeting.
  for (let n = 0; n < 9; n++) {
    let before = add([pick(done)], n < 5 ? 'claimed' : 'open')
    for (let k = 0, long = 4 + n; k < long; k++) before = add([before.id, ...(k === 2 && open.length > 30 ? [pick(open.slice(0, -8)).id] : [])])
  }
  // Fans: one that many wait for, and one that waits for many.
  for (const wide of [34, 18, 11]) {
    const root = add([pick(done)], 'claimed')
    const fan = Array.from({ length: wide }, () => add([root.id]))
    add(fan.slice(0, Math.floor(wide / 2)).map((one) => one.id))
  }
  while (items.length < count) add(random() < 0.45 ? [pick(random() < 0.6 ? open : items.slice(40)).id] : [])
  const state = new Map(items.map((item) => [item.id, item.state]))
  for (const item of items) item.waits = item.state === 'open' ? item.needs.filter((need) => !['completed', 'closed'].includes(state.get(need)!)) : []
  return items
}
/** What pensum would tell of one of them. */
export const wholeOf = (items: ManyItem[], id: string) => {
  const byId = new Map(items.map((item) => [item.id, item]))
  const item = byId.get(id)!
  const row = (id: string) => byId.get(id)!
  return { item, needs: item.needs.map(row), makes_possible: items.filter((one) => one.needs.includes(id)), holds: items.filter((one) => one.place === id), places: item.place ? [{ id: item.place, title: row(item.place).title }] : [], texts: [{ name: 'description', text: `${item.title}. It is wanted by those at the counter.` }], memories: [], comments: [], notes: [], history: [] }
}
