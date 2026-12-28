// A list that live data does not move under the user's hand. While the pointer or the keyboard is in it, or it is
// scrolled, its order stands and only the values in it change; how many are new is said, and a click brings them in.
// When the hand is gone the new order is taken as one movement. What the user changes, as by a filter, counts at once.
import { untrack } from 'svelte'
import { travel } from './move.ts'

export type Steady<T> = {
  readonly all: T[]
  readonly fresh: number
  hold: (element: HTMLElement) => () => void
  take: () => void
  add: (more: T[]) => void
}

export function steady<T>(now: () => T[], id: (one: T) => string | number, by: () => unknown = () => ''): Steady<T> {
  let held = $state.raw<T[] | null>(null)
  const current = $derived(now())
  const all = $derived.by(() => {
    if (!held) return current
    const is = new Map(current.map((one) => [id(one), one]))
    return held.map((one) => is.get(id(one)) ?? one)
  })
  const fresh = $derived.by(() => {
    if (!held) return 0
    const known = new Set(held.map(id))
    return current.reduce((sum, one) => sum + Number(!known.has(id(one))), 0)
  })
  let element: HTMLElement | null = null
  let near = false
  const inHand = () => near || (element?.scrollTop ?? 0) > 0 || !!element?.querySelector(':focus-visible')
  const look = () => {
    const hand = inHand()
    if (hand && !held) held = current
    else if (!hand && held) travel(() => (held = null))
  }
  $effect(() => {
    by()
    untrack(() => held && (held = current))
  })
  return {
    get all() {
      return all
    },
    get fresh() {
      return fresh
    },
    take() {
      travel(() => (held = current))
      element?.scrollTo({ top: 0 })
    },
    /** More of the same list, asked for by the user, at its end. */
    add(more) {
      if (held) held = [...held, ...more]
    },
    hold(on) {
      element = on
      const enter = () => ((near = true), look())
      const leave = () => ((near = false), look())
      const later = () => setTimeout(look)
      on.addEventListener('pointerenter', enter)
      on.addEventListener('pointerleave', leave)
      on.addEventListener('focusin', look)
      on.addEventListener('focusout', later)
      on.addEventListener('scroll', look, { passive: true })
      return () => {
        element = null
        on.removeEventListener('pointerenter', enter)
        on.removeEventListener('pointerleave', leave)
        on.removeEventListener('focusin', look)
        on.removeEventListener('focusout', later)
        on.removeEventListener('scroll', look)
      }
    },
  }
}
