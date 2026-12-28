// Load, limits and tokens, asked for while the page that shows them is open.
import { clock } from './clock.svelte.ts'
import { data, get } from './data.svelte.ts'
import { travel } from './move.ts'
import { startOf } from './progress.ts'
import { route } from './route.svelte.ts'
import { lastDays, type Allowance, type Load, type Share, type Used } from './usage.ts'

/** So often the tokens are added up anew while agents write. */
const REST = 10_000
/** How many days the chart shows. */
export const DAYS = 30

class Usage {
  load = $state.raw<Load | null>(null)
  limits = $state.raw<Allowance[] | null>(null)
  used = $state.raw<Used | null>(null)
  wrong = $state('')
  /** What an agent uses rises and falls from look to look. The order goes by a mean of the last looks, so that rows
      change their places only when it means something. */
  #mean = new Map<string, number>()
  shares = $state.raw<Share[]>([])

  take(load: Load) {
    const mean = new Map(load.agents.map((share) => [share.agent, (this.#mean.get(share.agent) ?? share.cpu) * 0.85 + share.cpu * 0.15]))
    this.#mean = mean
    const weight = (share: Share) => mean.get(share.agent)! + share.memory / (load.whole.memory?.[1] ?? 1e12)
    travel(() => {
      this.load = load
      this.shares = load.agents.toSorted((a, b) => weight(b) - weight(a))
    })
  }
}
export const usage = new Usage()

/** What the address says of the tokens: which days, whose, and whether what came from the cache counts. */
export const chosen = {
  get range() {
    return route.ask('days') || '7'
  },
  get day() {
    return Number(route.ask('day')) || 0
  },
  get cache() {
    return route.ask('cache') === 'with'
  },
  get filters() {
    return (['account', 'model', 'project'] as const).map((name) => ({ name, value: route.ask(name) })).filter(({ value }) => value)
  },
}

/** Keeps the numbers up to date as long as whoever calls it is there. */
export function follow() {
  $effect(() => {
    void data.load
    const stop = new AbortController()
    get<Load>('load', {}, stop.signal).then((load) => usage.take(load), () => {})
    return () => stop.abort()
  })
  // Asking for the limits lets officina ask the apps for them, which is done only for somebody who looks.
  const minute = $derived(Math.floor(clock.now / 60_000))
  $effect(() => {
    void [data.limits, minute]
    if (document.hidden) return
    const stop = new AbortController()
    get<Allowance[]>('allowances', {}, stop.signal).then((limits) => (usage.limits = limits), () => {})
    return () => stop.abort()
  })
  let turn = $state(0)
  let last = 0
  $effect(() => {
    void data.agents
    const timer = setTimeout(() => ((last = performance.now()), turn++), Math.max(0, last ? REST - (performance.now() - last) : 0))
    return () => clearTimeout(timer)
  })
  const today = $derived(startOf(clock.now, 'day'))
  const query = $derived.by(() => {
    const days = lastDays(today, DAYS)
    const { day, range, cache, filters } = chosen
    const at = days.indexOf(day)
    const time = at >= 0 ? { since: day, until: days[at + 1] } : { since: days.at(-Number(range)) ?? days[0] }
    return JSON.stringify({ days: days.join(), ...time, cache, ...Object.fromEntries(filters.map(({ name, value }) => [name, value])) })
  })
  $effect(() => {
    if (!turn) return
    const stop = new AbortController()
    get<Used>('used', JSON.parse(query), stop.signal).then(
      (used) => travel(() => ((usage.used = used), (usage.wrong = ''))),
      (e) => stop.signal.aborted || (usage.wrong = e.message),
    )
    return () => stop.abort()
  })
}
