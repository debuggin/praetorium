// From the text of a reference to the thing it names, as far as this machine knows it.
import { asThing, plain } from './code.ts'
import { data, get } from './data.svelte.ts'
import { read, type Named } from './reference.ts'

const known = (id: string) => (data.byId.has(id) ? 'task' : data.memoryById.has(id) ? 'memory' : null)
export const named = (text: string) => read(text, known)

/** The name that the ways of officina use; none when it is not known here. */
export async function thingOf(one: Named): Promise<string | null> {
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
