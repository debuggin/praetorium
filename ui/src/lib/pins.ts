import { titles } from './grid.ts'
import { hiding } from './filters.ts'
import { word } from './heat.ts'
import { capital } from './words.ts'
import { plugins } from './plugins.svelte.ts'

const names: Record<string, string> = {
  work: `${word('running')} now`, claimed: word('claimed'), next: 'Starting next', finished: 'Finished today',
  left: 'What is left', speed: 'Today beside a usual day', asked: 'Who asked what',
  cpu: 'CPU', gpu: 'GPU', memory: 'Memory', disks: 'Disks', loaded: 'Agent utilisation',
  tasks: 'Tasks', agents: 'Agents', history: 'History', memories: 'Memories', objects: 'Objects',
  pace: 'Finished and opened', course: 'What is left', heat: 'When agents ask the tools', code: 'Code',
}

/** The states that a pinned view hides, by their words. */
const hidden = (view: string, states: string) => {
  const all = states.split(',')
  return [...(view === 'tasks' ? hiding(new Set(all)) : all)].map(word).join(', ')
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
  const title = kind === 'plugin' ? plugins.title(source) : kind === 'search' ? 'Search' : kind === 'list' || kind === 'chart' || kind === 'graph' ? name : kind[0].toUpperCase() + kind.slice(1)
  const detail = kind === 'plugin' ? [...words.values()].join(', ') : kind === 'list' || kind === 'chart' || kind === 'graph'
    ? [...words].map(([k,v]) => (k === 'q' || k === 'from' ? v : capital(k) + ' ' + (k === 'hide' ? hidden(view, v) : v))).join(', ')
    : value
  return { kind, value, view, words, filter, title, detail }
}

export function label(source: string) {
  if (titles[source]) return titles[source]
  const { title, detail } = pinOf(source)
  return [title, detail].filter(Boolean).join(' - ')
}
