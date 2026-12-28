// What the words of a text from a chat stand for: what the page holds is known at once, the rest is looked up. Nothing of
// the text is sent but single words, and those only to praetorium itself.
import { asThing } from './code.ts'
import { data, get, type Agent, type Call, type Memory } from './data.svelte.ts'
import { known, thingOf } from './named.svelte.ts'
import { certain, keyOf, settle, tokens, type Answer, type Ask, type Spoken, type Token } from './text.ts'

type Place = { path: string; line: number | null; name: string | null; is_type: boolean }
type Reply = { is: Answer | null; places?: Place[] }
/** A memory that holds no more, with what tabula says became of it. */
type Gone = { memory: Memory; gone: string | null }
/** What the page does not hold of the things that were found. */
export type Learned = { agents: Map<string, Agent>; calls: Map<string, Call>; gone: Map<string, Gone> }

/** So many words are looked up at once: a browser has six lines to one address, and the pages need theirs. */
const HANDS = 4
/** Names of functions that are asked for together. */
const TOGETHER = 6
const MOST = 12
const lost: Answer = { things: [], lost: true }
const found = (things: string[]): Answer => ({ things: things.slice(0, MOST) })
const pathOf = (thing: string) => thing.replace(/^\w+:/, '').replace(/(?:#.*|:\d+)$/, '')
const folderOf = (path: string) => path.replace(/[\\/][^\\/]*$/, '')
/** Whether an id begins as those of memories do. */
const isMemory = (id: string) => data.memories.some((one) => one.id.split('-')[0] === id.split('-')[0])

/** Tells what a text names, again and again as more of it is known, and at last why some of it could not be looked up. */
export async function lookUp(text: string, tell: (all: Spoken[], learned: Learned) => void, signal: AbortSignal): Promise<string[]> {
  const ask = <T>(path: string, query?: Record<string, unknown>) => get<T>(path, query, signal)
  const wrong = new Set<string>()
  const failed = (e: Error) => void (signal.aborted || wrong.add(e.message))
  const names = new Map<string, string[]>()
  for (const [name, id] of await ask<[string, string][]>('spoken/names').catch((e) => (failed(e), []))) names.get(name)?.push(id) ?? names.set(name, [id])

  const words = tokens(text, { projects: data.projects, names })
  const commits = words.flatMap((one) => (one.what === 'commit' ? [one.q] : [])).sort((a, b) => b.length - a.length)
  const replies = new Map<string, Reply>()
  const learned: Learned = { agents: new Map(), calls: new Map(), gone: new Map() }

  function ofId(id: string): Answer | null {
    const is = known(id)
    if (is !== 'missing') return is && { things: [`${is}:${id}`] }
    if (learned.gone.has(id)) return { things: [`memory:${id}`] }
    return isMemory(id) && !replies.has(`gone ${id}`) ? null : lost
  }
  /** The files that the text speaks of, each with the names by which it does. */
  function files() {
    const all = new Map<string, Set<string>>()
    for (const [key, { is, places }] of replies)
      for (const path of places?.map(({ path }) => path) ?? (key.startsWith('file ') ? is?.things.map(pathOf) : undefined) ?? []) (all.get(path) ?? all.set(path, new Set()).get(path)!).add(key.replace(/^function /, ''))
    return all
  }
  function answers(token: Token, near: Map<string, Set<string>>): Answer | null {
    if (token.what === 'id') return ofId(token.q)
    if (token.what === 'project') return { things: [`project:${token.q}`] }
    if (token.what === 'agent' && names.has(token.q)) return found(names.get(token.q)!.map((id) => `agent:${id}`))
    if (token.what === 'named' && (token.named.kind === 'task' || token.named.kind === 'memory')) return ofId(token.named.id)
    const reply = replies.get(keyOf(token))
    if (token.what === 'function') {
      const places = certain(token.q, reply?.places ?? [], near, text.slice(text.lastIndexOf('\n', token.from) + 1).split('\n', 1)[0])
      // A name that so many have says nothing.
      return places.length && places.length <= MOST ? { things: places.map(({ path, line, name }) => asThing(path, name!, line)) } : null
    }
    // As long as not all is read, an agent that is not known may only not be known yet.
    if (token.what === 'agent' && reply?.is?.lost && !data.state?.ready) return null
    // Only when an item was finished with it.
    if (token.what === 'commit' && token.plain && reply?.is?.key?.length !== 40) return null
    return reply?.is ?? null
  }

  /** What else the text names that says where its files and functions are, what it names most often first. */
  function about() {
    const [counts, folders, near] = [new Map<string, number>(), new Set<string>(), files()]
    const add = (name: string, n: number) => void counts.set(name, (counts.get(name) ?? 0) + n)
    for (const one of words) {
      const is = answers(one, near)
      const items = (is?.things ?? []).flatMap((thing) => (thing.startsWith('task:') ? (data.byId.get(thing.slice(5)) ?? []) : []))
      if (one.what === 'project') add(one.q, 3)
      else if (one.what === 'file') {
        if (/[\\/]/.test(one.q)) folders.add(is?.things.length === 1 ? folderOf(pathOf(is.things[0])) : one.q)
      } else for (const item of items) add(item.project, items.length === 1 ? 3 : 1 / items.length)
    }
    // A branch or a folder called like an item is where the work on it is done.
    const copies = words.flatMap((one) => (one.what === 'id' && /[\\/]/.test(text[one.from - 1] ?? '') ? [one.q] : []))
    return [...[...new Set(copies)].slice(0, 2), ...[...counts].sort((a, b) => b[1] - a[1]).map(([name]) => name).slice(0, 3), ...[...folders].slice(0, 30)].join('\n')
  }

  async function look(one: Ask, near: string): Promise<Answer | null> {
    if (one.what === 'commit') {
      const all = await ask<{ id: string; hash: string | null }[]>('spoken/commit', { q: one.q })
      if (!all.length) return lost
      const own = all.filter(({ hash }) => hash)
      // Those that the text itself names come first.
      const told = (own.length ? own : all).toSorted((a, b) => Number(text.includes(b.id)) - Number(text.includes(a.id)))
      return { ...found(told.map(({ id }) => `task:${id}`)), key: own[0]?.hash ?? commits.find((other) => other.startsWith(one.q)) }
    }
    if (one.what === 'agent') {
      const ids = await ask<string[]>('spoken/agent', { q: one.q })
      return ids.length ? found(ids.map((id) => `agent:${id}`)) : lost
    }
    if (one.what === 'file') {
      const places = await ask<Place[]>('spoken/file', { q: one.q, line: one.line, about: near })
      // With its line it is the function there; else it is the file.
      return places.length ? found(places.map(({ path, line, name }) => (name ? asThing(path, name, line) : `file:${path}${line ? `:${line}` : ''}`))) : null
    }
    if (one.what !== 'named') return null
    if (one.named.kind === 'agent') return look({ what: 'agent', q: one.named.id }, near)
    const thing = await thingOf(one.named)
    return thing ? { things: [thing] } : lost
  }

  type Work = { keys: string[]; look: () => Promise<Reply[]> }
  /** What has to be looked up of these words: where a file is looked for is known by the items that the text names, and
      where a function is by its files. */
  function wanted(step: string): Work[] {
    const all = new Map<string, Work>()
    const functions = new Set<string>()
    const near = about()
    for (const one of words) {
      const [key, id] = [keyOf(one), one.what === 'id' ? one.q : one.what === 'named' && 'id' in one.named ? one.named.id : '']
      const own = one.what === 'function' ? 'functions' : one.what === 'file' ? (/[\\/]/.test(one.q) ? 'paths' : 'names') : 'ids'
      if (own !== step || one.what === 'project' || (one.what === 'agent' && names.has(one.q))) continue
      if (one.what === 'function') {
        // What is a file, or a part of its name, is no function.
        if (!words.some((other) => other.what === 'file' && other.from <= one.from && other.to >= one.to && replies.get(keyOf(other))?.is)) functions.add(one.q)
      } else if (one.what === 'id' || (one.what === 'named' && (one.named.kind === 'task' || one.named.kind === 'memory'))) {
        // It may be a memory that holds no more: those are in no list, but tabula still knows them.
        if (known(id) !== 'missing' || !isMemory(id)) continue
        const gone = async () => {
          // That there is none is an answer; anything else says nothing about the memory.
          const is = await ask<Gone>(`memory/${id}`).catch((e) => (/no memory/i.test(e.message) ? null : Promise.reject(e)))
          if (is) learned.gone.set(id, is)
          return [{ is: null }]
        }
        all.set(id, { keys: [`gone ${id}`], look: gone })
      } else all.set(key, { keys: [key], look: async () => [{ is: await look(one, near) }] })
    }
    const each = [...functions]
    for (let at = 0; at < each.length; at += TOGETHER) {
      const some = each.slice(at, at + TOGETHER)
      const look = async () => {
        const places = new Map(await ask<[string, Place[]][]>('spoken/functions', { q: some.join('\n'), about: near }))
        return some.map((name): Reply => ({ is: null, places: places.get(name) ?? [] }))
      }
      all.set(`functions ${at}`, { keys: some.map((name) => `function ${name}`), look })
    }
    return [...all.values()]
  }

  const all = () => {
    const near = files()
    return settle(words, (token) => answers(token, near))
  }
  const say = () => signal.aborted || tell(all(), learned)
  /** Of agents that have ended, and of calls, the page knows only what it asks for. */
  const details = (): Work[] =>
    all().flatMap(({ answer: { things } }) => (things.length === 1 ? things : [])).flatMap((thing) => {
      const [kind, id] = [thing.slice(0, thing.indexOf(':')), thing.slice(thing.indexOf(':') + 1)]
      if (kind === 'agent' && !data.liveById.has(id)) return { keys: [], look: async () => (learned.agents.set(id, (await ask<{ agent: Agent }>('agent', { id })).agent), []) }
      return kind === 'call' ? { keys: [], look: async () => (learned.calls.set(id, await ask<Call>(`call/${id}`)), []) } : []
    })
  say()
  for (const step of ['ids', 'details', 'paths', 'names', 'functions']) {
    const queue = step === 'details' ? details() : wanted(step)
    const hand = async () => {
      for (let next = queue.shift(); next && !signal.aborted; next = queue.shift()) {
        const work = next
        await work.look().then((is) => work.keys.forEach((key, n) => replies.set(key, is[n])), failed)
        say()
      }
    }
    await Promise.all(Array.from({ length: HANDS }, hand))
  }
  return [...wrong]
}
