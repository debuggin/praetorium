// What hangs on what: from any thing its links, each with its name and how many stand at either end.
import { asThing, last, plain, type Found } from './code.ts'
import { data, finished, get, holderOf, type Agent, type Call, type Item } from './data.svelte.ts'
import { split } from './route.svelte.ts'

export type Link = {
  /** Read from `from` to `to`, as in "p-aaaaa depends on p-bbbbb". */
  name: string
  from: string
  to: string
  /** So many stand at the end of `from`, and so many at the end of `to`. */
  ends: [number, number]
  /** What a thing has from the one above it, and which one that is. */
  via?: string
}
export type Known = { agents: Map<string, Agent>; calls: Map<string, Call> }

const placeOf = (item: Item) => (item.place ? `task:${item.place}` : `project:${item.project}`)
const below = (item: Item) => data.held.get(item.id)?.length ?? 0
const tops = (project: string) => data.tasks.filter((item) => item.project === project && !item.place)
/** What claims an item is one agent; an agent may hold several. */
const held = (agent: string) => data.claimedBy.get(agent)?.length ?? 0
const inPlace = (item: Item) => (item.place ? below(data.byId.get(item.place) ?? item) : tops(item.project).length)

/** The memories an item rests on through what it stands in. */
function inherited(item: Item) {
  const found: { id: string; via: string }[] = []
  const seen = new Set(item.memories)
  for (let up = item.place ? data.byId.get(item.place) : undefined; up; up = up.place ? data.byId.get(up.place) : undefined)
    for (const id of up.memories) if (!seen.has(id)) seen.add(id), found.push({ id, via: up.id })
  return found
}

function ofItem(item: Item): Link[] {
  const own = `task:${item.id}`
  const resting = (id: string) => data.resting.get(id)?.length ?? 0
  const after = data.after.get(item.id) ?? []
  const holder = item.state === 'claimed' && holderOf(item)
  return [
    { name: 'belongs to', from: own, to: placeOf(item), ends: [inPlace(item), 1] },
    ...(data.held.get(item.id) ?? []).map((one): Link => ({ name: 'belongs to', from: `task:${one.id}`, to: own, ends: [below(item), 1] })),
    ...item.needs.map((id): Link => ({ name: 'depends on', from: own, to: `task:${id}`, ends: [data.after.get(id)?.length ?? 1, item.needs.length] })),
    ...after.map((one): Link => ({ name: 'depends on', from: `task:${one.id}`, to: own, ends: [after.length, one.needs.length] })),
    ...item.memories.map((id): Link => ({ name: 'rests on', from: own, to: `memory:${id}`, ends: [resting(id), item.memories.length] })),
    ...inherited(item).map(({ id, via }): Link => ({ name: 'rests on', from: own, to: `memory:${id}`, ends: [resting(id), data.byId.get(via)!.memories.length], via })),
    ...(holder ? [{ name: 'claimed by', from: own, to: `agent:${holder}`, ends: [held(holder), 1] } as Link] : []),
  ]
}

function ofMemory(id: string): Link[] {
  const own = `memory:${id}`
  const near = new Set([...(data.links[id] ?? []), ...Object.keys(data.links).filter((other) => data.links[other].includes(id))])
  const count = (id: string) => data.links[id]?.length ?? 1
  const resting = data.resting.get(id) ?? []
  const place = data.memoryById.get(id)?.place
  return [
    ...(place && data.projects.includes(place) ? [{ name: 'holds in', from: own, to: `project:${place}`, ends: [data.memories.filter((one) => one.place === place).length, 1] } as Link] : []),
    ...[...near].map((other): Link => ({ name: 'linked to', from: own < `memory:${other}` ? own : `memory:${other}`, to: own < `memory:${other}` ? `memory:${other}` : own, ends: own < `memory:${other}` ? [count(other), near.size] : [near.size, count(other)] })),
    ...resting.map((item): Link => ({ name: 'rests on', from: `task:${item.id}`, to: own, ends: [resting.length, item.memories.length] })),
  ]
}

const named = (call: Call) => {
  const ids = [...new Set(`${call.args} ${call.answer ?? ''}`.match(/\b[a-z]{1,8}-[a-z0-9]{4,6}\b/g))]
  return ids.flatMap((id) => (data.byId.has(id) ? [`task:${id}`] : data.memoryById.has(id) ? [`memory:${id}`] : []))
}

/** All links of a thing. What is learned of agents and calls on the way is put into `known`. */
export async function linksOf(thing: string, known: Known): Promise<Link[]> {
  const [kind, id] = split(thing)
  if (kind === 'task') return data.byId.has(id) ? ofItem(data.byId.get(id)!) : []
  if (kind === 'memory') return ofMemory(id)
  if (kind === 'project') {
    const all = tops(id)
    // What is open comes first; what is finished is there as well.
    return all.toSorted((a, b) => Number(finished(a)) - Number(finished(b))).map((item) => ({ name: 'belongs to', from: `task:${item.id}`, to: thing, ends: [all.length, 1] }))
  }
  if (kind === 'agent') {
    const [whole, calls] = await Promise.all([get<{ agent: Agent; parent: Agent | null; children: Agent[] }>('agent', { id }), get<{ calls: Call[]; total: number }>('calls', { agent: id })])
    const [family, siblings] = [[whole.agent, whole.parent, ...whole.children], whole.parent?.children ?? 0]
    for (const one of family) if (one) known.agents.set(one.id, one)
    for (const call of calls.calls) known.calls.set(String(call.n), call)
    const claimed = data.claimedBy.get(id) ?? []
    const started = whole.parent && !siblings ? (await get<{ children: Agent[] }>('agent', { id: whole.parent.id })).children.length : siblings
    return [
      ...(whole.parent ? [{ name: 'started by', from: thing, to: `agent:${whole.parent.id}`, ends: [started, 1] } as Link] : []),
      ...whole.children.map((one): Link => ({ name: 'started by', from: `agent:${one.id}`, to: thing, ends: [whole.children.length, 1] })),
      ...claimed.map((item): Link => ({ name: 'claimed by', from: `task:${item.id}`, to: thing, ends: [claimed.length, 1] })),
      ...calls.calls.map((call): Link => ({ name: 'made by', from: `call:${call.n}`, to: thing, ends: [calls.total, 1] })),
    ]
  }
  if (kind === 'call') {
    const call = await get<Call>(`call/${id}`)
    const { agent } = await get<{ agent: Agent }>('agent', { id: call.agent })
    known.calls.set(id, call)
    known.agents.set(agent.id, agent)
    const things = named(call)
    const counts = await Promise.all(things.slice(0, 12).map((one) => get<{ total: number }>('calls', { q: split(one)[1] }).then(({ total }) => total)))
    return [
      { name: 'made by', from: thing, to: `agent:${call.agent}`, ends: [agent.calls, 1] },
      ...things.map((one, n): Link => ({ name: 'names', from: thing, to: one, ends: [counts[n] ?? 1, things.length] })),
    ]
  }
  const [file, rest] = id.split('#')
  const name = rest.split(':')[0]
  const found = await get<Found>('code', { pattern: `\\b${name}\\b`, path: file })
  const part = found.files.flatMap((one) => one.parts).find((part) => part.name && last(part.name) === name)
  if (!part) return []
  const root = data.roots.map(plain).filter((root) => `${file.toLowerCase()}/`.startsWith(`${root.toLowerCase()}/`)).sort((a, b) => b.length - a.length)[0] ?? file
  const of = (site: { path: string; name: string; line: number }) => asThing(`${root}/${site.path}`, site.name, site.line)
  // Forma tells the callers of the function that was asked for; how many others each of them calls it does not say.
  return [
    ...part.called_by.map((site): Link => ({ name: 'calls', from: of(site), to: thing, ends: [part.called_by.length, 0] })),
    ...part.calls.map((site): Link => ({ name: 'calls', from: thing, to: of(site), ends: [0, part.calls.length] })),
  ]
}
