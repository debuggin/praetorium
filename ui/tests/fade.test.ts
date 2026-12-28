// Every line over the last hour, and the strip of calls, cools towards the past in the same way.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

test('a line goes from ash to the colour that its newest point has', async () => {
  const page = await site.open('#/agents')
  try {
    // The harbour sees no machine counters. Give each disk a line of its own.
    const at = Date.now()
    const disks = ['Pier', 'Quay'].map((name, i) => ({ name, busy: 20 + 30 * i, read: 0, written: 0 }))
    const whole = { threads: 4, cpu: 25, memory: [1024, 4096], disks, gpu: null }
    const hour = [15_000, 0].map((ago) => ({ at: at - ago, cpu: 25, memory: 25, disks: { Pier: 20, Quay: 50 }, gpu: null, agents: [0, 0] }))
    await page.route('**/api/load', (route) => route.fulfill({ json: { at, whole, hour, agents: [], untold: [] } }))
    await page.goto(site.url + '#/usage')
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
      const strip = [...document.querySelectorAll('.loom path[stroke-linecap]:not(.dull)')].map(stopsOf)
      return { ash: getComputedStyle(ash).color, hours, strip }
    })
    assert.equal(found.hours.length, 4, 'processors, memory and both disks')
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
