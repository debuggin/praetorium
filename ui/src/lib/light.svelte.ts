// Light or dark: as the system has it, unless one of the two is chosen. The boards have a choice of their own, apart from
// that of the other pages, and what is opened from a board looks as the board does.
import { route } from './route.svelte.ts'
import { visits } from './store.ts'

export const ways = [
  { key: 'system', name: 'System' },
  { key: 'light', name: 'Light' },
  { key: 'dark', name: 'Dark' },
]
// What was chosen is remembered under these names. Under `theme` the first version wrote light or dark by itself, which nobody
// had chosen.
const KEPT = { pages: 'light-or-dark', boards: 'light-or-dark.boards' }
visits.removeItem('theme')
function kept(name: string) {
  const is = visits.getItem(name)
  return ways.some(({ key }) => key === is) ? is! : 'system'
}

const machine = matchMedia('(prefers-color-scheme: light)')
function brightness(key: string) {
  const value = Number(visits.getItem(key) ?? 100)
  return value >= 0 && value <= 100 ? value : 100
}
class Light {
  #all = $state({ pages: kept(KEPT.pages), boards: kept(KEPT.boards) })
  #machine = $state(machine.matches)
  #of = $derived<keyof typeof KEPT>(route.onBoard ? 'boards' : 'pages')
  // A board, its plugin pages and anything opened over it share the same screen.
  #key = $derived(route.onBoard && !route.bare ? 'board.brightness.' + ((route.board || route.view).split('/')[1] ?? '') : '')
  #brightness = $derived(this.#key ? brightness(this.#key) : 100)
  constructor() {
    machine.addEventListener('change', () => (this.#machine = machine.matches))
    window.addEventListener('storage', ({ key }) => {
      if (key && key === this.#key) this.#brightness = brightness(key)
    })
  }
  /** What is chosen for what one sees. */
  get set() {
    return this.#all[this.#of]
  }
  choose(key: string) {
    this.#all[this.#of] = key
    visits.setItem(KEPT[this.#of], key)
  }
  /** Another program frames a widget and gives it no switch: it is dark. */
  get theme() {
    if (route.bare) return 'dark'
    return this.set === 'system' ? (this.#machine ? 'light' : 'dark') : this.set
  }
  get brightness() {
    return this.#key && this.theme === 'dark' ? this.#brightness : null
  }
  brighten(value: number) {
    this.#brightness = value
    visits.setItem(this.#key, String(value))
  }
}
export const light = new Light()
export function shine() {
  const root = document.documentElement
  root.dataset.theme = light.theme
  const value = light.brightness ?? 100
  const mix = (bright: string, dim: string) =>
    value === 100 ? '' : value === 0 ? `var(${dim})` : `color-mix(in oklab, var(${bright}) ${value}%, var(${dim}))`
  root.style.setProperty('--ink', mix('--bright', '--bright-2'))
  root.style.setProperty('--ink-2', mix('--bright-2', '--dim-2'))
  root.style.setProperty('--ink-3', mix('--bright-3', '--dim-3'))
}
// Before anything is drawn, or what opens would begin in the other colours.
shine()
