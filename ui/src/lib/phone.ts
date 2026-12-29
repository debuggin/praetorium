import { MediaQuery } from 'svelte/reactivity'
/** Whether a finger is what the screen is first used with. */
export const touch = matchMedia('(pointer: coarse)').matches
/** A phone, upright or on its side: there the menu is one bar with the first views, and what stands beside a view comes
    over it. The styles ask the same. */
export const phone = new MediaQuery('(max-width: 640px), (max-height: 500px) and (pointer: coarse)')
/** Whether a window of this size is one. */
export const isPhone = (width: number, height: number) => width <= 640 || (height <= 500 && touch)
