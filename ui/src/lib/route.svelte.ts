// Where the page is: `#/tasks/p-abcde?project=x`. All of it stands in the address, so that a view can be kept or opened anew.

function read() {
  const [path, query] = location.hash.replace(/^#\/?/, '').split('?')
  const [view, ...rest] = path.split('/')
  return { view: view || 'start', id: decodeURIComponent(rest.join('/')), query: new URLSearchParams(query) }
}

class Route {
  now = $state.raw(read())
  constructor() {
    addEventListener('hashchange', () => (this.now = read()))
  }
  get view() {
    return this.now.view
  }
  get id() {
    return this.now.id
  }
  ask(name: string) {
    return this.now.query.get(name) ?? ''
  }
  /** Changes words of the query and leaves the rest; each is a filter, so none makes a step to go back to. */
  set(words: Record<string, string>) {
    const query = new URLSearchParams(this.now.query)
    for (const [name, value] of Object.entries(words)) value ? query.set(name, value) : query.delete(name)
    history.replaceState(null, '', to(this.view, this.id, Object.fromEntries(query)))
    this.now = read()
  }
}

export function to(view: string, id = '', query: Record<string, string> = {}) {
  const words = new URLSearchParams(Object.entries(query).filter(([, value]) => value))
  const path = id ? `${view}/${encodeURIComponent(id)}` : view
  return `#/${path}${words.size ? `?${words}` : ''}`
}

export const route = new Route()
export const go = (address: string) => (location.hash = address)
