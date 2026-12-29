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
class Light {
  #all = $state({ pages: kept(KEPT.pages), boards: kept(KEPT.boards) })
  #machine = $state(machine.matches)
  #of = $derived<keyof typeof KEPT>(route.onBoard ? 'boards' : 'pages')
  constructor() {
    machine.addEventListener('change', () => (this.#machine = machine.matches))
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
}
export const light = new Light()
export const shine = () => void (document.documentElement.dataset.theme = light.theme)
// Before anything is drawn, or what opens would begin in the other colours.
shine()
