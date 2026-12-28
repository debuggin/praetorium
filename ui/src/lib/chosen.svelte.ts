import { data } from './data.svelte.ts'
import { route } from './route.svelte.ts'

/** The project that a view shows when the address names none: the one with the most items. */
export function settleProject() {
  $effect(() => {
    if (route.ask('project') || !data.tasks.length) return
    const own = route.id && data.byId.get(route.id)?.project
    const sizes = [...Map.groupBy(data.tasks, (item) => item.project)].sort((a, b) => b[1].length - a[1].length)
    route.set({ project: own || sizes[0][0] })
  })
}
