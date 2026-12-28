// Which tone of ember what has: the parts of one chart, and each agent.
import type { Agent } from './data.svelte.ts'

/** By how many parts there are: as far from each other as they can be. */
const TAKEN = [[], [3], [2, 5], [1, 3, 5], [1, 3, 4, 6], [1, 2, 3, 5, 6], [1, 2, 3, 4, 5, 6]]
/** The names of the tones of so many parts; beyond six they begin again. */
export const tones = (n: number) => Array.from({ length: n }, (_, k) => `tone-${(TAKEN[n] ?? TAKEN[6])[k % 6]}`)

/** Those of the parts of a day's tokens: output, uncached and cached input. */
export const PARTS = ['part-1', 'part-2', 'part-3']

/** The main agent has ember itself; the others these, in an order in which two that follow each other are far apart. */
const MAIN = 'tone-3'
const OTHERS = [1, 5, 9, 6, 7, 12, 2, 14, 8, 4, 10, 13, 11].map((n) => `tone-${n}`)
/** So many are remembered, also those that have ended: praetorium finds the agents again one after the other when it
    begins. */
const MOST = 200

type One = Pick<Agent, 'id' | 'parent' | 'sub' | 'updated'>
/** Each agent below the one that started it, when that one is among them. Of those that one agent started, the longest
    silence comes first. */
export function rowsOf<T extends One>(agents: T[]) {
  const ids = new Set(agents.map((agent) => agent.id))
  const below = Map.groupBy(agents, (agent) => (agent.parent && ids.has(agent.parent) ? agent.parent : ''))
  const rows: { agent: T; depth: number }[] = []
  const add = (id: string, depth: number) => {
    for (const agent of (below.get(id) ?? []).toSorted((a, b) => (a.updated ?? 0) - (b.updated ?? 0))) rows.push({ agent, depth }), add(agent.id, depth + 1)
  }
  add('', 0)
  return rows
}
/** The tone of each agent that lives, by its id. Who has one keeps it. A new one gets the one that the fewest have, and never
    that of its neighbours in the list. */
export function toned(had: ReadonlyMap<string, string>, living: One[]) {
  const rows = rowsOf(living)
  const all = new Map(had)
  const count = new Map<string, number>()
  const give = (id: string, tone: string) => (all.set(id, tone), count.set(tone, (count.get(tone) ?? 0) + 1))
  for (const { agent } of rows) if (had.has(agent.id)) give(agent.id, had.get(agent.id)!)
  if (!count.has(MAIN)) {
    // Several may have been started by nobody: the main one is that with the most below it.
    const under = (at: number) => rows.findIndex(({ depth }, n) => n > at && depth <= rows[at].depth) - at
    const roots = rows.flatMap(({ agent, depth }, at) => (depth || agent.sub || agent.parent || had.has(agent.id) ? [] : [{ id: agent.id, n: under(at) < 0 ? rows.length - at : under(at) }]))
    const main = roots.sort((a, b) => b.n - a.n)[0]
    if (main) give(main.id, MAIN)
  }
  rows.forEach(({ agent }, at) => {
    if (all.has(agent.id)) return
    const beside = [rows[at - 1], rows[at + 1]].map((row) => row && all.get(row.agent.id))
    const free = OTHERS.filter((tone) => !beside.includes(tone))
    give(agent.id, free.reduce((best, tone) => ((count.get(tone) ?? 0) < (count.get(best) ?? 0) ? tone : best)))
  })
  const lives = new Set(living.map(({ id }) => id))
  for (const id of all.keys()) if (all.size > MOST && !lives.has(id)) all.delete(id)
  return all
}
