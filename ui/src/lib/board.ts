import type { Agent, Item } from './data.svelte.ts'

/** An open input tool is evidence. Silence, a prompt or punctuation alone tells us nothing. */
export function question(agent: Agent) {
  return agent.state === 'running' && agent.turn === 'open' ? agent.doing.find((step) => step.questions?.length) : undefined
}

/** Count each direct dependency once even if the same agent holds two prerequisites. */
export function waiting(agents: Agent[], claimed: Map<string, Item[]>, after: Map<string, Item[]>) {
  return agents.flatMap((agent) => {
    const ask = question(agent)
    if (!ask) return []
    const items = (claimed.get(agent.id) ?? []).flatMap((item) => (after.get(item.id) ?? []).filter((next) => next.waits.includes(item.id)))
    const blocked = [...new Map(items.map((item) => [item.id, item])).values()]
    return [{ agent, ask, blocked }]
  }).sort((a, b) => b.blocked.length - a.blocked.length || a.ask.at - b.ask.at)
}

/** Only a conversation that is still open to its user can take an answer. */
export function replies(agents: Agent[]) {
  return agents.filter((a) => (a.state === 'idle' || a.state === 'running') && !a.sub && !a.parent && !a.scripted && a.turn === 'done' && a.last_line)
    .sort((a, b) => (b.turned ?? 0) - (a.turned ?? 0))
}

export function urgent(a: Item, b: Item) {
  return (a.priority ?? 9) - (b.priority ?? 9) || (a.created ?? Infinity) - (b.created ?? Infinity)
}
