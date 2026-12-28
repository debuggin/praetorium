// The nodes of a graph on a phone: cards as narrow as lets two stand beside each other, and as high as their titles.
import { innerWidth } from 'svelte/reactivity/window'
import { phone } from './phone.ts'
import type { Dot } from '../parts/Graph.svelte'

export const LETTERS = '500 14px "Hanken Grotesk Variable"'
/** Room between two columns, and at both sides of the picture. */
const [BETWEEN, SIDES] = [10, 12]
/** The most lines of a title; a memory may be a page long, and all of it stands in the sheet. */
const MOST = 6
const wide = () => Math.min(182, Math.floor(((innerWidth.current ?? 390) - SIDES - BETWEEN) / 2))
/** So many cards stand beside each other on the screen. */
export const across = () => Math.max(2, Math.floor(((innerWidth.current ?? 390) - SIDES + BETWEEN) / (wide() + BETWEEN)))

/** On a phone the node with its title broken into lines; elsewhere as it is. */
export function card(dot: Dot): Dot {
  if (!phone.current) return dot
  const w = wide()
  const lines = broken(dot.title, w - 22)
  return { ...dot, w, h: 34 + lines.length * 17, lines }
}

const kept = new Map<string, string[]>()
let canvas: CanvasRenderingContext2D | null = null
let ready = false
function broken(text: string, width: number): string[] {
  canvas ??= document.createElement('canvas').getContext('2d')!
  // Until the font is there the letters of another one are measured, and that is not kept.
  if (!ready && document.fonts.check(LETTERS)) (ready = true), kept.clear()
  const key = `${width} ${text}`
  const known = kept.get(key)
  if (known) return known
  canvas.font = LETTERS
  const fits = (line: string) => canvas!.measureText(line).width <= width
  const lines: string[] = []
  let line = ''
  for (let word of text.split(/\s+/)) {
    if (line && fits(`${line} ${word}`)) {
      line += ` ${word}`
      continue
    }
    if (line) lines.push(line)
    // A path or a name without a space is broken where the line ends.
    while (!fits(word)) {
      let end = word.length - 1
      while (end > 1 && !fits(word.slice(0, end))) end--
      lines.push(word.slice(0, end))
      word = word.slice(end)
    }
    line = word
    if (lines.length >= MOST) break
  }
  lines.push(line)
  const shown = lines.length > MOST ? [...lines.slice(0, MOST - 1), `${lines[MOST - 1].slice(0, -1).trimEnd()}…`] : lines
  kept.set(key, shown)
  return shown
}
