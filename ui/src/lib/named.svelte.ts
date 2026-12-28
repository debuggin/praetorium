// From the text of a reference to the thing it names, as far as this machine knows it.
import { asThing, plain } from './code.ts'
import { data, get, type Agent, type Call } from './data.svelte.ts'
import { read, write, type Named } from './reference.ts'

export const known = (id: string) => {
  if (data.byId.has(id)) return 'task'
  if (data.memoryById.has(id)) return 'memory'
  // It looks like one of ours, by how those that are known begin.
  const alike = (one: { id: string }) => one.id.split('-')[0] === id.split('-')[0]
  return /\d/.test(id) && (data.tasks.some(alike) || data.memories.some(alike)) ? 'missing' : null
}
export const named = (text: string) => read(text, known)

/** The name that the ways of praetorium use; none when it is not known here. */
export async function thingOf(one: Named): Promise<string | null> {
  if (one.kind === 'missing') return null
  if (one.kind === 'call') {
    const call = await get<{ n: number }>('call_at', { agent: one.agent, line: one.line }).catch(() => null)
    return call && `call:${call.n}`
  }
  if (one.kind === 'code') {
    const root = data.roots.find((root) => plain(root).split('/').at(-1) === one.project)
    return root ? asThing(`${plain(root)}/${one.path}`, one.name, one.line) : null
  }
  return `${one.kind}:${one.id}`
}

/** One thing leads to itself, several to a group of them. */
export async function wayTo(all: Named[]) {
  const things = (await Promise.all(all.map(thingOf))).filter((thing) => thing !== null)
  if (things.length < 2) return things[0] ?? null
  return groupOf(things)
}
export const groupOf = (things: string[]) => `group:${things.map(encodeURIComponent).join(',')}`
export const thingsIn = (id: string) => id.split(',').map(decodeURIComponent)

/** How a thing is written, by all that is known of it here. */
export function lineFor(thing: string, more?: { agents: Map<string, Agent>; calls: Map<string, Call> }): string {
  const [kind, id] = [thing.slice(0, thing.indexOf(':')), thing.slice(thing.indexOf(':') + 1)]
  if (kind === 'task' && data.byId.has(id)) return write.task(data.byId.get(id)!)
  if (kind === 'memory' && data.memoryById.has(id)) return write.memory(data.memoryById.get(id)!)
  if (kind === 'project') return write.project(id)
  if (kind === 'call' && more?.calls.has(id)) return write.call(more.calls.get(id)!)
  if (kind === 'agent') return write.agent(data.liveById.get(id) ?? more?.agents.get(id) ?? { id, app: 'agent', project: null, name: data.names.get(id) ?? null, started: null })
  if (kind === 'code') {
    const [path, name] = id.split('#')
    const root = data.roots.map(plain).filter((root) => `${path.toLowerCase()}/`.startsWith(`${root.toLowerCase()}/`)).sort((a, b) => b.length - a.length)[0]
    const [word, line] = name.split(':')
    return root ? write.code(root.split('/').at(-1)!, path.slice(root.length + 1), Number(line) || null, word) : `${path}${line ? `:${line}` : ''} "${word}"`
  }
  return id
}
