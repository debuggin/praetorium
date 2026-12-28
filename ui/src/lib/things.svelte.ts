// What the panel shows, fetched once and kept, so that the way back shows it at once. It is asked for again each time.
import { get } from './data.svelte.ts'

const kept = new Map<string, unknown>()

export function thing<T>(path: () => string, query: () => Record<string, unknown> = () => ({}), again: () => unknown = () => 0) {
  const key = $derived(path() && `${path()} ${JSON.stringify(query())}`)
  let state = $state.raw<{ key: string; is: T | null; wrong: string }>({ key: '', is: null, wrong: '' })
  $effect(() => {
    if (!path()) return
    again()
    const own = key
    const stop = new AbortController()
    get<T>(path(), query(), stop.signal).then(
      (is) => {
        kept.delete(own)
        kept.set(own, is)
        if (kept.size > 60) kept.delete(kept.keys().next().value!)
        state = { key: own, is, wrong: '' }
      },
      (e) => stop.signal.aborted || (state = { key: own, is: null, wrong: e.message }),
    )
    return () => stop.abort()
  })
  return {
    get is(): T | null {
      return state.key === key ? state.is : ((kept.get(key) as T) ?? null)
    },
    get wrong() {
      return state.key === key ? state.wrong : ''
    },
  }
}
