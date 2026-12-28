// Every line over the last hour, and the strip of calls, cools towards the past in the same way.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { officina, type Officina } from './officina.ts'

let site: Officina
before(async () => (site = await officina()))
after(() => site?.stop())

test('a line goes from ash to the colour that its newest point has', async () => {
  const page = await site.open('#/usage')
  try {
    await page.locator('section', { has: page.getByRole('heading', { name: 'Disks' }) }).locator('.hour circle').first().waitFor()
    const found = await page.evaluate(() => {
      const ash = document.createElement('i')
      ash.style.color = 'var(--ash)'
      document.body.append(ash)
      const stopsOf = (line: Element) => {
        const fade = document.getElementById(line.getAttribute('stroke')!.match(/^url\(#(.+)\)$/)?.[1] ?? '')
        return fade instanceof SVGLinearGradientElement ? [...fade.children].map((stop) => [stop.getAttribute('offset'), getComputedStyle(stop).stopColor]) : []
      }
      const hours = [...document.querySelectorAll('.hour svg')].flatMap((svg) => {
        const dots = [...svg.querySelectorAll('circle:not([opacity])')].map((dot) => getComputedStyle(dot).fill)
        return [...svg.querySelectorAll('path[stroke-linejoin]')].map((line, n) => ({ stops: stopsOf(line), newest: dots[n] }))
      })
      const strip = [...document.querySelectorAll('.loom path[stroke-linecap]')].map(stopsOf)
      return { ash: getComputedStyle(ash).color, hours, strip }
    })
    assert.ok(found.hours.length >= 3, 'processors, memory and at least one disk')
    for (const { stops, newest } of found.hours) {
      assert.deepEqual(stops.map(([offset]) => offset), ['0', '.7', '1'])
      assert.equal(stops[0][1], found.ash)
      assert.equal(stops[2][1], newest)
    }
    assert.equal(found.strip.length, 3)
    for (const stops of found.strip) assert.deepEqual(stops, found.hours[0].stops, 'as the line of the processors')
  } finally {
    await page.close()
  }
})
