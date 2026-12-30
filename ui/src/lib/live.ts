// The queries of plugins whose answers are on this page now. The program asks the source again and again, once for all pages,
// and tells by the news under which number there is another answer; the page then fetches it.
export type Column = { name: string; type: string }
export type Answer = { /** Since when it is so. */ at: number; columns?: Column[]; rows?: Record<string, unknown>[]; json?: unknown }
export type Raw = { at: number; columns?: Column[]; rows?: unknown[][]; json?: unknown }
type Told = { n: number; answer?: Raw; wrong?: string }
export type Listener = { show: (answer: Answer) => void; wrong: (message: string) => void }
type One = { plugin: string; query: string; values: string; every: number; n: number; early?: Set<number>; asks: number; last: Answer | string | null; all: Set<Listener> }

/** Each row as an object, by the names of the columns. */
export function named({ rows, ...answer }: Raw): Answer {
  const names = answer.columns?.map(({ name }) => name)
  return names && rows ? { ...answer, rows: rows.map((row) => Object.fromEntries(names.map((name, n) => [name, row[n]]))) } : answer
}
/** The same values give the same text, however they were written down. */
export const valuesOf = (values: Record<string, unknown> = {}) => JSON.stringify(Object.fromEntries(Object.entries(values).filter(([, value]) => value !== undefined).sort(([a], [b]) => (a < b ? -1 : 1))))

type Fetch = (one: { plugin: string; query: string; values: string; every: number }) => Promise<Told>

export class Live {
  #all = new Map<string, One>()
  /** Whether the news is heard. Only then the program can tell this page of answers, and it is not asked before. */
  #on = false
  #fetch: Fetch
  #leave: (n: number) => void
  constructor(fetch: Fetch, leave: (n: number) => void) {
    this.#fetch = fetch
    this.#leave = leave
  }

  watch(plugin: string, query: string, values: Record<string, unknown>, every: number, listener: Listener) {
    const text = valuesOf(values)
    const key = `${plugin}/${query} ${text} ${every}`
    let one = this.#all.get(key)
    if (!one) {
      one = { plugin, query, values: text, every, n: 0, asks: 0, last: null, all: new Set() }
      this.#all.set(key, one)
      if (this.#on) this.#join(one)
    }
    const own = one
    own.all.add(listener)
    // Not before the caller has what this gives back.
    if (own.last !== null) queueMicrotask(() => own.all.has(listener) && this.#tell(own, listener))
    return () => {
      if (!own.all.delete(listener) || own.all.size) return
      this.#all.delete(key)
      if (own.n) this.#leave(own.n)
    }
  }
  #tell({ last }: One, { show, wrong }: Listener) {
    if (typeof last === 'string') wrong(last)
    else if (last) show(last)
  }
  /** The news can overtake the reply that gives this query its number. On reconnect even an old query can get a new number. */
  #join(one: One) {
    one.early = new Set()
    void this.#ask(one)
  }
  async #ask(one: One) {
    const turn = ++one.asks
    const told: Told = await this.#fetch(one).catch((e: Error) => ({ n: 0, wrong: e.message }))
    // All have gone while it was asked, so the program has to be told now.
    if (!one.all.size) return void (told.n && this.#leave(told.n))
    if (turn !== one.asks) return
    one.n = told.n || one.n
    const changed = one.early?.has(told.n)
    one.early = undefined
    if (changed && this.#on) return void this.#ask(one)
    // The source takes its time, and the news will tell.
    if (!told.answer && told.wrong === undefined) return
    one.last = told.answer ? named(told.answer) : (told.wrong ?? '')
    for (const listener of [...one.all]) this.#tell(one, listener)
  }
  /** The news is heard, from now on or again: what was asked before is no longer known there. */
  begin() {
    this.#on = true
    for (const one of this.#all.values()) this.#join(one)
  }
  end() {
    this.#on = false
  }
  /** There is another answer under this number. */
  hears(n: number) {
    for (const one of this.#all.values()) {
      if (one.early) one.early.add(n)
      else if (one.n === n) void this.#ask(one)
    }
  }
}
