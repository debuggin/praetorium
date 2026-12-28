import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { PARTS, rowsOf, toned } from './tones.ts'

const one = (id: string, parent: string | null = 'main', updated = 0) => ({ id, parent, sub: !!parent, updated })
const crew = (from: number, to: number) => Array.from({ length: to - from }, (_, n) => one(`mate ${from + n}`, 'main', from + n))

test('the main agent has ember, and thirteen others have a tone of their own', () => {
  const tones = toned(new Map(), [one('lone', null), one('main', null), ...crew(0, 12)])
  assert.equal(tones.get('main'), 'tone-3')
  assert.equal(new Set(tones.values()).size, 14)
})
test('an agent keeps its tone while others come and go and the order changes', () => {
  const first = toned(new Map(), [one('main', null), ...crew(0, 8)])
  const later = [one('main', null), ...crew(4, 12).map((mate, n) => ({ ...mate, updated: 100 - n }))]
  const second = toned(first, later)
  for (const { id } of later) if (first.has(id)) assert.equal(second.get(id), first.get(id), id)
  assert.equal(new Set(later.map(({ id }) => second.get(id))).size, 9, 'the new ones take what nobody has')
  assert.deepEqual(toned(second, []), second, 'when praetorium begins again it knows them still')
})
test('with more agents than tones no two beside each other have the same', () => {
  let tones = toned(new Map(), [one('main', null), ...crew(0, 30)])
  tones = toned(tones, [one('main', null), ...crew(0, 60)])
  const rows = rowsOf([one('main', null), ...crew(0, 60)]).map(({ agent }) => tones.get(agent.id))
  rows.forEach((tone, n) => n && assert.notEqual(tone, rows[n - 1], `${n}`))
})
test('the parts of a day are one family, and about as far from each other to the eye, in both themes and where they are dimmed', () => {
  const [dark, light] = readFileSync(new URL('../look.css', import.meta.url), 'utf8').split("[data-theme='light']")
  const lit = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
  /** OKLab: there a distance is as large as it looks, lightness, strength and hue together. */
  const lab = (rgb: number[]) => {
    const [r, g, b] = rgb.map(lit)
    const [l, m, s] = [0.4122 * r + 0.5363 * g + 0.0515 * b, 0.2119 * r + 0.6807 * g + 0.1074 * b, 0.0883 * r + 0.2817 * g + 0.63 * b].map(Math.cbrt)
    return [0.2105 * l + 0.7936 * m - 0.0041 * s, 1.978 * l - 2.4286 * m + 0.4506 * s, 0.0259 * l + 0.7828 * m - 0.8087 * s]
  }
  const apart = (a: number[], b: number[]) => Math.hypot(...lab(a).map((v, k) => v - lab(b)[k]))
  const shine = (rgb: number[]) => 0.2126 * lit(rgb[0]) + 0.7152 * lit(rgb[1]) + 0.0722 * lit(rgb[2]) + 0.05
  for (const [name, theme] of Object.entries({ dark, light })) {
    const colour = (of: string) => [0, 2, 4].map((at) => Number.parseInt(theme.match(new RegExp(`--${of}: #(\\w{6})`))![1].slice(at, at + 2), 16) / 255)
    const card = colour('card')
    const all = PARTS.map(colour)
    // The days outside the range are drawn like this (parts/Days.svelte).
    const dimmed = all.map((rgb) => rgb.map((v, k) => 0.45 * v + 0.55 * card[k]))
    for (const [three, least] of [[all, 0.19], [dimmed, 0.09]] as const) {
      const [first, second] = [apart(three[0], three[1]), apart(three[1], three[2])]
      assert.ok(Math.min(first, second) > least && Math.max(first, second) < 1.35 * Math.min(first, second), `${name}: ${first} and ${second}`)
    }
    const strong = all.map((rgb) => Math.hypot(...lab(rgb).slice(1)))
    const hues = all.map((rgb) => (Math.atan2(lab(rgb)[2], lab(rgb)[1]) * 180) / Math.PI)
    assert.ok(Math.min(...strong) > 0.08 && strong[1] === Math.max(...strong), `${name}: none is white, grey or black, and the middle is the strongest: ${strong}`)
    assert.ok(hues.every((hue) => hue > 30 && hue < 65), `${name}: all are orange: ${hues}`)
    for (const rgb of all) assert.ok(Math.max(shine(rgb), shine(card)) / Math.min(shine(rgb), shine(card)) > 1.9, `${name}: seen on the card`)
  }
})
