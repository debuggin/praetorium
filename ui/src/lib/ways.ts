// The ways of the calls, from an account over a model to a tool, as both pictures of them read them.
import { data } from './data.svelte.ts'
import { to } from './route.svelte.ts'
import { model } from './words.ts'

export type Way = { app: string; account: string | null; model: string | null; tool: string; count: number; fresh: number }
/** What a way passes in each of the three columns. An account is named by its app and its owner. */
export const keys: ((way: Way) => string)[] = [(way) => `${way.app}|${data.ownerOf(way.app, way.account) ?? ''}`, (way) => way.model ?? '?', (way) => way.tool]
export const called = (name: string) => model(name === '?' ? null : name)

/** The calls in the history that pass all of these: a name, or none, for each column. */
export function callsOf(names: (string | undefined)[], since: number) {
  const [account, as, tool] = names
  const [app, own] = account?.split('|') ?? []
  return to('history', { ...(app && { app, account: data.foldersOf(app, own || null) }), ...(as && { model: as }), ...(tool && { tool }), since: String(since) })
}
