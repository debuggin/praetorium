import { toned } from './tones.ts'
import { app, nameOf } from './words.ts'
import { Live } from './live.ts'
import { travel } from './move.ts'
import { toldSince } from './progress.ts'
import { visits } from './store.ts'

// What the program told, kept while the page is open, and fetched again when it says that something changed.

export type Item = {
  id: string
  project: string
  kind: string
  state: string
  priority: number | null
  title: string
  holder: string | null
  waits: string[]
  place: string | null
  needs: string[]
  memories: string[]
  created: number | null
  states: [number, string][]
}
export type Memory = { id: string; place: string; text: string; near: number | null }
export type Agent = {
  id: string
  app: string
  account: string
  sub: boolean
  parent: string | null
  name: string | null
  role: string | null
  model: string | null
  project: string | null
  cwd: string | null
  prompt: string | null
  latest: string | null
  turn: 'open' | 'done' | 'killed' | null
  last_line: string | null
  scripted: boolean
  turned: number | null
  started: number | null
  updated: number | null
  state: 'running' | 'idle' | 'ended' | 'unknown'
  why: string
  calls: number
  children: number
  ended: number
  file: string | null
  doing: Doing[]
}
/** A step that has begun and has no result yet. */
export type Doing = { id: string; tool: string; text: string; note: string | null; at: number; questions?: string[] }
/** Who holds a claimed item, the last sign of that agent, and the last call that named the item. */
export type Claim = { id: string; holder: string | null; state: Agent['state']; seen: number | null; named: number | null; call: number | null }
export type Call = {
  n: number
  at: number
  took: number | null
  outcome: 'unanswered' | 'answered' | 'failed' | 'refused' | 'notrun' | 'untold'
  tool: string
  name: string
  agent: string
  app: string
  model: string | null
  by: string | null
  account: string | null
  project: string | null
  sub: boolean | null
  line: number | null
  file: string | null
  args: string
  answer: string | null
}
export type Home = { app: string; path: string; account: string }
export type State = {
  tools: { name: string; url: string | null }[]
  homes: Home[]
  reading: { first: boolean; done: number; total: number }
  ready: number
  wrong: string[]
  /** Why it isn't known which programs run. */
  unseen: string | null
  data: string
}
export type Mark = [at: number, tool: string, state: number]

/** The view changes after the hash. The choice before it belongs to this tab, including its live stream. */
export function api(path: string, words = new URLSearchParams()) {
  if (new URLSearchParams(location.search).get('private') === '1') words.set('private', '1')
  return `/api/${path}${words.size ? `?${words}` : ''}`
}

/** What a page asks for waits until its stream of news is open, or cannot be opened: what is told before that never reaches
    the page, so an answer from before could stay as it is. */
let listening: Promise<unknown> = Promise.resolve()
export const heard = () => listening

export async function get<T>(path: string, query: Record<string, unknown> = {}, signal?: AbortSignal): Promise<T> {
  const given = Object.entries(query).filter(([, value]) => value !== '' && value !== null && value !== undefined)
  const words = new URLSearchParams(given.map(([name, value]) => [name, String(value)]))
  await heard()
  const answer = await fetch(api(path, words), { signal }).catch((e) => {
    if (e.name === 'AbortError') throw e
    throw new Error('Praetorium does not run any more. Start it again and reload this page.')
  })
  const body = await answer.json().catch((e) => {
    if (e.name === 'AbortError') throw e
    return { error: `Praetorium answered ${answer.status} with something that is no data.` }
  })
  if (!answer.ok || body?.error) throw new Error(body.error)
  return body
}

/** Counts how often one question is asked. Each time it gives what says, once the answer is there, whether it counts: no
    newer one was taken. So the page never goes back, and an answer is shown also when it was asked again already. */
export function turns() {
  let [asked, taken] = [0, 0]
  return () => {
    const n = ++asked
    return () => n > taken && !!(taken = n)
  }
}

/** The name of this page for the program, which knows by it what is shown here. */
const PAGE = Array.from(crypto.getRandomValues(new Uint8Array(8)), (n) => n.toString(16).padStart(2, '0')).join('')

class Data {
  state = $state.raw<State | null>(null)
  tasks = $state.raw<Item[]>([])
  projects = $state.raw<string[]>([])
  /** The memories that hold for all of a project. */
  heldByAll = $state.raw<Record<string, string[]>>({})
  tasksAway = $state<string | null>(null)
  unread = $state(0)
  memories = $state.raw<Memory[]>([])
  links = $state.raw<Record<string, string[]>>({})
  memoriesAway = $state<string | null>(null)
  claims = $state.raw<Claim[]>([])
  live = $state.raw<Agent[]>([])
  /** The tone of ember that each agent has. The browser remembers it, so that it is the same after a reload. */
  tones = $state.raw(new Map<string, string>(JSON.parse(visits.getItem('tones') ?? '[]')))
  homes = $state.raw<{ app: string; account: string; /** The folders that stand for it. */ homes: string[]; /** As whom its app says one is signed in. */ called: string | null; agents: number }[]>([])
  marks = $state.raw<Mark[]>([])
  /** Since when the program does not answer, and since when a tool does not. What was known stays. */
  gone = $state<number | null>(null)
  away = $state.raw<{ tool: string; why: string; since: number }[]>([])
  /** Whether the first answer is there: until then a view says that it waits, and not that there is nothing. */
  has = $state({ tasks: false, memories: false, agents: false, marks: false })
  /** Goes up when there are new calls or agents, for the views that ask for pages of them. */
  calls = $state(0)
  agents = $state(0)
  /** Goes up when an agent begins or ends, and when code that is shown was changed. */
  ends = $state(0)
  code = $state(0)
  /** Goes up when the load of the machine was measured. */
  load = $state(0)
  /** Goes up when an app has told of the limits of an account. */
  limits = $state(0)
  /** Goes up when it was changed where the program listens. */
  network = $state(0)
  boards = $state(0)
  /** Goes up when the news begins to be heard, at first and after each pause. */
  heard = $state(0)
  /** What plugins show now of their sources. */
  answers = new Live(
    ({ plugin, query, values, every }) => get(`plugin/${plugin}/${encodeURIComponent(query)}`, { values, page: PAGE, every: every || '' }),
    (n) => void get('plugins/leave', { page: PAGE, n }).catch(() => {}),
  )

  byId = $derived(new Map(this.tasks.map((item) => [item.id, item])))
  held = $derived(gather(this.tasks, (item) => (item.place ? [item.place] : [])))
  after = $derived(gather(this.tasks, (item) => item.needs))
  resting = $derived(gather(this.tasks, (item) => item.memories))
  /** Since when it is told what was finished. */
  since = $derived(toldSince(this.tasks))
  memoryById = $derived(new Map(this.memories.map((memory) => [memory.id, memory])))
  claimedBy = $derived(gather(this.tasks.filter((item) => item.state === 'claimed'), (item) => holderOf(item) ?? []))
  /** The name of an account, the same wherever it is shown. */
  nameOf(key: string, account: string | null) {
    return nameOf(this.homes, key, account)
  }
  /** The account that a folder stands for, by the name of its first folder. */
  ownerOf(key: string, account: string | null) {
    return this.homes.find((home) => home.app === key && home.homes.includes(account ?? ''))?.account ?? account
  }
  /** An account as a filter: all its folders. */
  foldersOf(key: string, account: string | null) {
    return this.homes.find((home) => home.app === key && home.homes.includes(account ?? ''))?.homes.join('|') ?? account ?? '?'
  }
  /** The app and the account as a text; parts/Account.svelte draws both. */
  accountOf(key: string, account: string | null) {
    return `${app(key)} (${this.nameOf(key, account)})`
  }
  /** In narrow filters the account name alone suffices unless another app has the same name. */
  accountLabel(key: string, account: string | null, narrow: boolean) {
    const label = this.nameOf(key, account)
    return narrow && !this.homes.some(home => home.app !== key && this.nameOf(home.app, home.account) === label)
      ? label : this.accountOf(key, account)
  }
  /** The tone of an agent; none when it has ended. */
  toneOf(id: string) {
    const state = this.liveById.get(id)?.state
    return state && state !== 'ended' ? this.tones.get(id) : undefined
  }
  liveById = $derived(new Map(this.live.map((agent) => [agent.id, agent])))

  /** Names of agents and calls as far as they were seen, for the way at the top and wherever only an id is told. */
  #named = $state.raw(new Map<string, string>())
  names = $derived(new Map([...this.#named, ...this.live.map((agent) => [agent.id, titleOf(agent)] as const)]))
  name(id: string, name: string) {
    if (this.#named.get(id) !== name) this.#named = new Map(this.#named).set(id, name)
  }
  roots = $state.raw<string[]>([])
  #away(tool: string, { away, since }: { away: string | null; since: number | null }) {
    this.away = [...this.away.filter((one) => one.tool !== tool), ...(away ? [{ tool, why: away, since: since ?? Date.now() }] : [])]
  }

  /** Listens for news while the page is in sight. A browser has only six lines to one address, so a page that nobody
      looks at gives its own back, and catches up when it is seen again. */
  follow() {
    let news: EventSource | null = null
    /** Lets go what waits for the stream. */
    let go: (() => void) | null = null
    const due = new Set<string>()
    let timer = 0
    let last = 0
    const listen = () => {
      if (document.hidden || news) return
      listening = new Promise<void>((done) => (go = done))
      this.refresh('all')
      news = new EventSource(api('news', new URLSearchParams({ page: PAGE })))
      news.onmessage = (message) => {
        due.add(message.data)
        // Some news was missed, and there may have been an answer among it.
        if (message.data === 'all') this.answers.begin()
        // What comes alone is shown at once; many agents that write at the same time make one refresh in a second.
        timer ||= window.setTimeout(() => {
          timer = 0
          last = performance.now()
          for (const what of due) this.refresh(what)
          due.clear()
        }, Math.max(30, 1000 - (performance.now() - last)))
      }
      news.onopen = () => {
        // The first time all is asked for already and only waits; after a lost connection it is asked for again.
        if (go) go()
        else this.refresh('all')
        go = this.gone = null
        this.heard++
        this.answers.begin()
      }
      news.onerror = () => {
        this.answers.end()
        this.gone ??= Date.now()
        go?.()
        go = null
      }
    }
    const rest = () => {
      news?.close()
      go?.()
      news = go = null
      this.answers.end()
    }
    listen()
    document.addEventListener('visibilitychange', () => (document.hidden ? rest() : listen()))
    addEventListener('pagehide', rest)
    addEventListener('pageshow', listen)
    setInterval(() => {
      const reading = this.state?.reading
      if (!document.hidden && (reading?.first || reading?.total)) this.refresh('state')
    }, 1000)
  }

  #turns = new Map<string, ReturnType<typeof turns>>()
  #ask<T>(path: string, take: (is: T) => void, query = {}) {
    if (!this.#turns.has(path)) this.#turns.set(path, turns())
    const counts = this.#turns.get(path)!()
    get<T>(path, query).then((is) => counts() && take(is), console.warn)
  }

  refresh(what: string) {
    const all = what === 'all'
    if (what.startsWith('answer ')) return this.answers.hears(Number(what.slice(7)))
    if (all || what === 'code') this.code++
    if (what === 'code') return
    if (all || what === 'checked') this.ends++
    if (all || what === 'load') this.load++
    if (what === 'load') return
    if (all || what === 'limits') this.limits++
    if (all || what === 'network') this.network++
    if (what === 'network') return
    if (all || what === 'boards') this.boards++
    if (what === 'boards') return
    if (all || what === 'roots') this.#ask<string[]>('roots', (roots) => (this.roots = roots))
    if (what === 'roots') return
    if (all || what === 'tasks' || what === 'calls' || what === 'checked') this.#ask<Claim[]>('claims', (claims) => travel(() => (this.claims = claims)))
    if (what === 'checked') return
    this.#ask<State>('state', (state) => (this.state = state))
    if (all || what === 'tasks') {
      this.#ask<{ ready: boolean; away: string | null; since: number | null; projects: string[]; held_by_all: Record<string, string[]>; items: Item[]; unread: number }>('tasks', (tasks) => travel(() => {
        this.tasksAway = tasks.items.length ? null : tasks.away
        this.#away('pensum', tasks)
        // On private pages two may have the same name, and all that is told of them stands under it.
        this.projects = [...new Set(tasks.projects)]
        this.heldByAll = tasks.held_by_all
        this.tasks = tasks.items
        this.unread = tasks.unread
        this.has.tasks = tasks.ready
      }))
    }
    if (all || what === 'memories') {
      this.#ask<{ ready: boolean; away: string | null; since: number | null; all: Memory[]; links: Record<string, string[]> }>('memories', (memories) => {
        this.memoriesAway = memories.all.length ? null : memories.away
        this.#away('tabula', memories)
        this.memories = memories.all
        this.links = memories.links
        this.has.memories = memories.ready
      })
    }
    if (all || what === 'agents' || what === 'calls' || what === 'limits') {
      this.#ask<{ live: Agent[]; homes: Data['homes'] }>('agents', (agents) => travel(() => {
        const ids = (all: Agent[]) => all.map((agent) => agent.id).sort().join()
        if (ids(agents.live) !== ids(this.live)) this.ends++
        this.live = agents.live
        const living = agents.live.filter(({ state }) => state !== 'ended')
        const tones = toned(this.tones, living)
        if (living.some(({ id }) => !this.tones.has(id))) visits.setItem('tones', JSON.stringify([...tones]))
        this.tones = tones
        this.homes = agents.homes
        this.has.agents = true
        this.agents++
      }), { live: true })
    }
    if (all || what === 'calls') {
      this.#ask<Mark[]>('strip', (marks) => {
        this.marks = marks
        this.has.marks = true
        this.calls++
      }, { hours: 24 * 90 })
    }
  }
}

function gather<T extends { id: string }>(all: T[], to: (one: T) => string | string[]) {
  const found = new Map<string, T[]>()
  for (const one of all) for (const id of [to(one)].flat()) found.get(id)?.push(one) ?? found.set(id, [one])
  return found
}

export const data = new Data()

/** What an agent is called: by its name, or by the beginning of what it was asked. */
export const titleOf = (agent: Pick<Agent, 'id' | 'name' | 'role' | 'prompt'>) => agent.name ?? agent.role ?? ((agent.prompt ?? '').replace(/\s+/g, ' ').slice(0, 80) || agent.id.slice(0, 8))

/** What an item rests on through what it stands in, the nearest first, each memory once. */
export function inherited(item: Item) {
  const seen = new Set(item.memories)
  const found: { id: string; via: string; all: number }[] = []
  const add = (via: string, all: string[]) => {
    for (const id of all) if (!seen.has(id)) seen.add(id), found.push({ id, via, all: all.length })
  }
  for (let up = data.byId.get(item.place ?? ''); up; up = data.byId.get(up.place ?? '')) add(up.id, up.memories)
  add(item.project, data.heldByAll[item.project] ?? [])
  return found
}

export const finished = (item: { state: string }) => item.state === 'completed' || item.state === 'closed'
/** An item as the board and the graphs show it: what waits is open, but cannot start; what was finished today is still warm. */
export function stage(item: { state: string; waits: string[]; states?: [number, string][] }) {
  if (item.state === 'open' && item.waits.length) return 'waiting'
  return item.state === 'completed' && (item.states?.at(-1)?.[0] ?? 0) >= new Date().setHours(0, 0, 0, 0) ? 'fresh' : item.state
}

/** The id of the agent that holds an item: the last part of its author, for a subagent the last two. */
export function holderOf(item: Item): string | null {
  const parts = item.holder?.split(' since ')[0].split('/')
  return parts && parts.length > 2 ? parts.slice(2).join('/') : null
}
