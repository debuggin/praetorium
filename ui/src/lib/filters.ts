import { clock } from './clock.svelte.ts'
import { data, stage, type Agent, type Item } from './data.svelte.ts'
import { todays } from './progress.ts'

type Filter = Record<string, string>

export const columnOf = (item: Item) => (item.state === 'completed' ? 'finished' : stage(item))
/** The states that are hidden. `completed` is from the time when what was closed stood among the finished ones: it hides both. */
export const hiding = (hidden: Set<string>) => new Set([...hidden].flatMap((state) => (state === 'completed' ? ['finished', 'closed'] : state)))
const HOUR = 3_600_000
/** The spans up to now that a list can be narrowed to: how the address names each, how it is called and how long it is. */
export const spans = [['1h', 'Last hour', HOUR], ['24h', '24 hours', 24 * HOUR], ['7d', '7 days', 168 * HOUR]] as const
/** A filter with such a span as the time it begins at. */
export function timed({ last, ...rest }: Filter, now = Date.now()): Filter {
  const span = spans.find(([key]) => key === last)
  return span ? { ...rest, since: String(now - span[2]), until: '' } : rest
}

const words = (q = '') => q.toLowerCase().split(/\s+/).filter(Boolean)

export function tasksMatching(filter: Filter, hidden: Set<string>) {
  const terms = words(filter.q)
  const off = hiding(hidden)
  const today = filter.today && new Set(todays(data.tasks, filter.today, clock.now))
  return (item: Item) =>
    (!today || today.has(item)) &&
    (!filter.kind || item.kind === filter.kind) &&
    (!filter.p || String(item.priority) === filter.p) &&
    (item.kind === 'epic' && filter.kind !== 'epic' ? !off.size : !off.has(columnOf(item))) &&
    terms.every((word) => `${item.id} ${item.title}`.toLowerCase().includes(word))
}

export function agentsMatching(filter: Filter) {
  const terms = words(filter.q)
  return (agent: Agent) =>
    (!filter.since || (agent.started ?? 0) >= Number(filter.since)) &&
    (!filter.until || (agent.started ?? 0) < Number(filter.until)) &&
    (!filter.app || agent.app === filter.app) &&
    (!filter.project || agent.project === filter.project) &&
    (!filter.account || filter.account.split('|').includes(agent.account)) &&
    terms.every((word) => `${agent.id} ${agent.name} ${agent.role} ${agent.model} ${agent.prompt}`.toLowerCase().includes(word))
}
