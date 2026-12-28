import { data } from './data.svelte.ts'
import { route, split } from './route.svelte.ts'

const sizes = () => [...Map.groupBy(data.tasks, (item) => item.project)].sort((a, b) => b[1].length - a[1].length)

/** The project that a view shows when the address names none: that of the chosen task, or the one with the most items. */
export function settleProject(needed = () => true) {
  $effect(() => {
    if (route.ask('project') || !data.tasks.length || !needed()) return
    const [kind, id] = split(route.way[0] ?? '')
    route.settle({ project: (kind === 'task' && data.byId.get(id)?.project) || sizes()[0][0] })
  })
}

/** The projects as a view offers them, the largest first. */
export function projects() {
  const known = new Map(sizes())
  return data.projects.map((key) => ({ key, n: known.get(key)?.length ?? 0 })).sort((a, b) => b.n - a.n)
}
/** All places where memories hold. */
export const places = () => [...Map.groupBy(data.memories, (memory) => memory.place)].map(([key, all]) => ({ key, n: all.length })).sort((a, b) => b.n - a.n)
/** Whether something stands in the project that is chosen; `all` is every one. */
export const inChosen = (item: { project: string }) => ['all', '', item.project].includes(route.ask('project'))
