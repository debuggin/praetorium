// What the browser keeps for these pages: over the visits, and for one tab. Within a frame of another site a browser that
// is told to block the cookies of others refuses both; then it is kept for as long as the page is open.
type Store = Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>
function store(which: 'localStorage' | 'sessionStorage'): Store {
  try {
    return window[which]
  } catch {
    const all = new Map<string, string>()
    return { getItem: (key) => all.get(key) ?? null, setItem: (key, value) => void all.set(key, value), removeItem: (key) => void all.delete(key) }
  }
}
export const visits = store('localStorage')
export const tab = store('sessionStorage')
