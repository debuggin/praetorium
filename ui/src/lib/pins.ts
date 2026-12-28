import { titles } from './grid.ts'

const names: Record<string, string> = {
  work: 'At work now', claimed: 'Claimed', next: 'What comes next', finished: 'Finished today',
  left: 'What is left', speed: 'Today beside a usual day', asked: 'Who asked what',
  cpu: 'CPU', gpu: 'GPU', memory: 'Memory', disks: 'Disks', loaded: 'Who loads this machine',
  tasks: 'Tasks', agents: 'Agents', history: 'History', memories: 'Memories', objects: 'Objects',
  pace: 'Finished and opened', course: 'What is left', heat: 'When agents ask the tools', code: 'Code',
}

/** Each source is one reference, a literal search, or a view followed by its own filter. */
export function pinOf(source: string) {
  const at = source.indexOf(':')
  const kind = source.slice(0, at)
  const value = source.slice(at + 1)
  const [view, query] = value.split('?')
  const words = new URLSearchParams(query)
  const filter = Object.fromEntries(words)
  const name = names[view] ?? view
  const title = kind === 'search' ? 'Search' : kind === 'list' || kind === 'chart' || kind === 'graph' ? name : kind[0].toUpperCase() + kind.slice(1)
  const detail = kind === 'list' || kind === 'chart' || kind === 'graph'
    ? [...words].map(([k,v]) => (k === 'q' || k === 'from' ? v : k + ' ' + v)).join(', ')
    : value
  return { kind, value, view, words, filter, title, detail }
}

export function label(source: string) {
  if (titles[source]) return titles[source]
  const { title, detail } = pinOf(source)
  return [title, detail].filter(Boolean).join(' - ')
}
