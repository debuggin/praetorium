// What opens over a page is a step on the way: back closes it. Here a part tells that it is such a one.
import { route, type Layer } from './route.svelte.ts'

/** A popover, by its element. */
export const popover = (name: string) => (element: HTMLElement) => {
  const turn = (event: Event) => ((event as ToggleEvent).newState === 'open' ? route.opens(name) : route.closes(name))
  element.addEventListener('beforetoggle', turn)
  const end = route.lays(name, { show: () => element.showPopover(), hide: () => element.hidePopover() })
  return () => {
    element.removeEventListener('beforetoggle', turn)
    end()
    route.closes(name)
  }
}

/** Anything else, by what says that it is open. */
export function onTop(name: string, open: () => boolean, layer: Layer) {
  $effect(() => route.lays(name, layer))
  const is = $derived(open())
  $effect(() => {
    if (!is) return
    route.opens(name)
    return () => route.closes(name)
  })
}
