import { data } from './data.svelte.ts'
import { route, split } from './route.svelte.ts'
import { count } from './words.ts'
import type { Group } from '../parts/Side.svelte'

const sizes = () => [...Map.groupBy(data.tasks, (item) => item.project)].sort((a, b) => b[1].length - a[1].length)

/** The project that a view shows when the address names none: that of the chosen task, or the one with the most items. */
export function settleProject() {
  $effect(() => {
    if (route.ask('project') || !data.tasks.length) return
    const [kind, id] = split(route.way[0] ?? '')
    route.set({ project: (kind === 'task' && data.byId.get(id)?.project) || sizes()[0][0] })
  })
}

export function projects(all = false): Group {
  const known = new Map(sizes())
  const parts = data.projects
    .map((name) => ({ name, count: known.get(name)?.length ?? 0 }))
    .sort((a, b) => b.count - a.count)
    .map(({ name, count: n }) => ({ key: name, name, count: n, on: route.ask('project') === name, pick: () => route.set({ project: name, epic: '' }), title: `${name}, ${count(n)} items` }))
  const every = { key: '', name: 'All projects', count: data.tasks.length, on: !route.ask('project'), pick: () => route.set({ project: '', epic: '' }) }
  return { name: 'Projects', parts: all ? [every, ...parts] : parts }
}
