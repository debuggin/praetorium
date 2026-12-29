// What one can begin from in the objects view: all things of one kind, or all that have one kind of link, the most first.
import { data, titleOf, type Agent, type Call } from './data.svelte.ts'

/** The kinds in the legend, and its links. A list is either one of the kinds or one of the links. */
export type Kind = 'project' | 'epic' | 'item' | 'memory' | 'agent' | 'call'
export type Way = 'holds' | 'contains' | 'depends' | 'rests' | 'linked' | 'started' | 'made' | 'claimed'
type List = { says: string; filter: string; /** The links that are opened out at the start, as the objects view names them. */ open: string[] }
export const lists: Record<Kind | Way, List> = {
  project: { says: 'Projects, ordered by items', filter: 'Filter projects by name', open: [] },
  epic: { says: 'Epics, ordered by links', filter: 'Filter epics by title or id', open: [] },
  item: { says: 'Items, ordered by links', filter: 'Filter items by title or id', open: [] },
  memory: { says: 'Memories, ordered by links', filter: 'Filter memories by text or id', open: [] },
  agent: { says: 'Agents, ordered by links', filter: 'Filter agents by name, prompt or id', open: [] },
  call: { says: 'Calls, ordered by time', filter: 'Filter calls by text', open: [] },
  holds: { says: 'Projects, ordered by epics', filter: 'Filter projects by name', open: ['belongs to false'] },
  contains: { says: 'Epics, ordered by items', filter: 'Filter epics by title or id', open: ['belongs to false'] },
  depends: { says: 'Items, ordered by dependencies', filter: 'Filter items by title or id', open: ['depends on true', 'depends on false'] },
  rests: { says: 'Items, ordered by memories', filter: 'Filter items by title or id', open: ['rests on true'] },
  linked: { says: 'Memories, ordered by links to others', filter: 'Filter memories by text or id', open: ['linked to true', 'linked to false'] },
  started: { says: 'Agents, ordered by agents started', filter: 'Filter agents by name, prompt or id', open: ['started by false'] },
  made: { says: 'Agents, ordered by calls made', filter: 'Filter agents by name, prompt or id', open: ['made by false'] },
  claimed: { says: 'Agents, ordered by assigned items', filter: 'Filter agents by name, prompt or id', open: ['claimed by false'] },
}
export const isList = (name: string): name is Kind | Way => name in lists

/** One line of a list: the thing, what it is called and how many links count for it here. */
export type Start = { thing: string; name: string; id: string; n?: number }
/** Those with the most first, and of those only what has any when it is links that are asked for. */
const most = (all: Start[], some: boolean) => all.filter((one) => !some || one.n).sort((a, b) => (b.n ?? 0) - (a.n ?? 0))

/** What is on the page already. `null`: the list has to be asked for. */
export function startsOf(list: Kind | Way): Start[] | null {
  const items = (epics: boolean, n: (id: string) => number, some: boolean) =>
    most(data.tasks.flatMap((item) => ((item.kind === 'epic') === epics ? [{ thing: `task:${item.id}`, name: item.title, id: item.id, n: n(item.id) }] : [])), some)
  const below = (id: string) => data.held.get(id)?.length ?? 0
  const waits = (id: string) => (data.byId.get(id)?.needs.length ?? 0) + (data.after.get(id)?.length ?? 0)
  const rests = (id: string) => data.byId.get(id)?.memories.length ?? 0
  const memories = (n: (id: string) => number, some: boolean) => most(data.memories.map(({ id, text }) => ({ thing: `memory:${id}`, name: text.split('\n')[0], id, n: n(id) })), some)
  const linked = (id: string) => data.links[id]?.length ?? 0
  const every = (id: string) => below(id) + waits(id) + rests(id) + 1 + Number(data.byId.get(id)?.state === 'claimed')
  const projects = (epics: boolean) => {
    const own = Map.groupBy(data.tasks.filter((item) => !epics || item.kind === 'epic'), (item) => item.project)
    return most(data.projects.map((name) => ({ thing: `project:${name}`, name, id: name, n: own.get(name)?.length ?? 0 })), epics)
  }
  const holding = () => most([...data.claimedBy].map(([id, all]) => ({ thing: `agent:${id}`, name: data.names.get(id) ?? id, id, n: all.length })), true)
  const ways: Record<string, () => Start[]> = {
    project: () => projects(false),
    holds: () => projects(true),
    epic: () => items(true, every, false),
    contains: () => items(true, below, true),
    item: () => items(false, every, false),
    depends: () => items(false, waits, true),
    rests: () => items(false, rests, true),
    memory: () => memories((id) => linked(id) + (data.resting.get(id)?.length ?? 0), false),
    linked: () => memories(linked, true),
    claimed: holding,
  }
  return ways[list]?.() ?? null
}
export const ofAgent = (agent: Agent, list: string): Start => ({ thing: `agent:${agent.id}`, name: titleOf(agent), id: agent.id, n: list === 'made' ? agent.calls : list === 'started' ? agent.children : agent.calls + agent.children })
export const ofCall = (call: Call): Start => ({ thing: `call:${call.n}`, name: `${call.tool} ${call.name}: ${call.args.replace(/\s+/g, ' ').slice(0, 120)}`, id: String(call.n) })
