import { finished, stage, type Agent, type Item } from './data.svelte.ts'

type Filter = Record<string, string>

export const columnOf = (item: Item) => (finished(item) ? 'completed' : stage(item))
const words = (q = '') => q.toLowerCase().split(/\s+/).filter(Boolean)

export function tasksMatching(filter: Filter, hidden: Set<string>) {
  const terms = words(filter.q)
  return (item: Item) =>
    (!filter.kind || item.kind === filter.kind) &&
    (!filter.p || String(item.priority) === filter.p) &&
    (item.kind === 'epic' && filter.kind !== 'epic' ? !hidden.size : !hidden.has(columnOf(item))) &&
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
