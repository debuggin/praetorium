import { api, data, get } from './data.svelte.ts'
import { route, to } from './route.svelte.ts'

export type Card = { source: string; x: number; y: number; w: number; h: number }
export type Board = { id: string; name: string; main: boolean; cards: Card[] | null; shelf: string[] }
type File = { boards: Board[] }
export const local = ['127.0.0.1', 'localhost'].includes(location.hostname)
export const address = (id: string) => to('board/' + id)
export const fresh = (name: string): Board => ({
  id: Array.from(crypto.getRandomValues(new Uint8Array(8)), (n) => n.toString(16).padStart(2, '0')).join(''),
  name: name.trim(), main: false, cards: null, shelf: [],
})

class Boards {
  all = $state.raw<Board[]>([])
  ready = $state(false)
  error = $state('')
  saving = $state(false)
  id = $derived(route.view.startsWith('board/') ? route.view.slice(6) : '')
  current = $derived(this.all.find((b) => b.id === this.id))
  #read = 0

  async read() {
    const n = ++this.#read
    try {
      const file = await get<File>('boards')
      if (n !== this.#read) return
      this.all = file.boards
      this.ready = true
      this.error = ''
    } catch (error) {
      if (n === this.#read) this.error = (error as Error).message
    }
  }

  async save(was: Board | null, board: Board | null) {
    this.saving = true
    try {
      const result = await fetch(api('boards/change'), {
        method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ was, board }),
      })
      const file = await result.json()
      if (!result.ok) throw new Error(file.error || 'Cannot save boards.toml.')
      this.#read++
      this.all = file.boards
      this.error = ''
      this.ready = true
    } finally {
      this.saving = false
    }
  }
}
export const boards = new Boards()

/** Open an item in the last ordinary window of this browser, if it is still there.
 * A private window only talks to other private windows. */
const group = 'officina.main.' + (new URLSearchParams(location.search).get('private') === '1' ? 'private' : 'ordinary')
const channel = new BroadcastChannel(group)
const own = crypto.getRandomValues(new Uint32Array(2)).join('-')
const onBoard = () => route.view === 'board' || !!boards.id
export function followWindows() {
  const focus = () => {
    if (!onBoard()) localStorage.setItem(group, own)
  }
  addEventListener('focus', focus)
  $effect(() => {
    if (onBoard()) {
      void data.boards
      void boards.read()
    } else focus()
  })
  channel.onmessage = ({ data }) => {
    if (onBoard() || data.to !== own || !data.href?.startsWith('#/')) return
    channel.postMessage({ opened: data.request })
    route.go(data.href)
    window.focus()
  }
}

export function inMain(event: MouseEvent) {
  if (event.defaultPrevented || event.button || event.metaKey || event.shiftKey || event.altKey || event.ctrlKey || !boards.current?.main) return
  const link = (event.target as Element).closest<HTMLAnchorElement>('.room a[href^="#/"]')
  if (!link) return
  const href = link.dataset.in ? to('start', {}, [link.dataset.in]) : link.hash
  const toWindow = localStorage.getItem(group)
  event.preventDefault()
  const open = () => window.open(location.pathname + location.search + href, group)
  if (!toWindow || toWindow === own) return void open()
  const request = own + performance.now()
  const answer = (e: MessageEvent) => {
    if (e.data.opened === request) {
      clearTimeout(timer)
      channel.removeEventListener('message', answer)
    }
  }
  channel.addEventListener('message', answer)
  channel.postMessage({ to: toWindow, href, request })
  const timer = setTimeout(() => {
    channel.removeEventListener('message', answer)
    if (!open()) route.go(href)
  }, 600)
}

/** Dragging a window between monitors need not resize it. Save on leaving it as well. */
export function rememberScreen(id: string) {
  if (!id || !local || new URLSearchParams(location.search).get('app') !== '1') return
  let timer: number
  let last = ''
  function save() {
    clearTimeout(timer)
    const body = JSON.stringify({ id, left: screenX, top: screenY, width: outerWidth, height: outerHeight })
    if (last === body || !outerWidth || !outerHeight) return
    last = body
    void fetch(api('boards/screen'), { method: 'POST', headers: { 'content-type': 'application/json' }, body, keepalive: true })
      .catch(() => (last = ''))
  }
  const later = () => { clearTimeout(timer); timer = window.setTimeout(save, 500) }
  addEventListener('resize', later)
  addEventListener('blur', save)
  addEventListener('pagehide', save)
  return () => {
    save()
    removeEventListener('resize', later)
    removeEventListener('blur', save)
    removeEventListener('pagehide', save)
  }
}
