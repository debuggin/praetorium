import { data, type Item } from './data.svelte.ts'

/** What is to be done, in one project or in all; epics only hold it. */
export const workOf = (project: string) => data.tasks.filter((item) => item.kind !== 'epic' && (!project || item.project === project))
export const within = (project: string) => (project ? ` of ${project}` : '')
export const endOf = (item: Item) => item.states.at(-1)?.[0] ?? 0
