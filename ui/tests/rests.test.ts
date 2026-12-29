// The bar of a board in its own window goes by itself ten seconds after it was last used. That takes its time here too, so it
// stands in a file of its own and beside the others.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

type Seen = Window & { went: number; used: number }
/** How long after the last use the bar went, by the page's own clock. */
async function rests(page: Page) {
  await page.waitForFunction(() => (window as unknown as Seen).went > 0, undefined, { timeout: 30_000 })
  return page.evaluate(() => (window as unknown as Seen).went - (window as unknown as Seen).used)
}
async function open() {
  const page = await site.browser.newPage({ hasTouch: true, viewport: { width: 2560, height: 720 } })
  await page.goto(`${site.url}?app=1#/board`)
  await page.locator('.drawer').waitFor({ state: 'attached' })
  await page.evaluate(() => {
    const seen = window as unknown as Seen
    const drawer = document.querySelector('.drawer')!
    new MutationObserver(() => (seen.went = drawer.hasAttribute('inert') ? performance.now() : 0)).observe(drawer, { attributeFilter: ['inert'] })
    dispatchEvent(new Event('praetoriumbar'))
    seen.used = performance.now()
  })
  return page
}
const stays = (page: Page, why: string) => page.locator('.drawer').evaluate((one) => one.hasAttribute('inert')).then((gone) => assert.ok(!gone, why))
/** The upper bound leaves room for a machine that is busy with other tests. */
const ten = (time: number) => assert.ok(time > 9_900 && time < 14_000, `it went after ${Math.round(time)} ms`)

test('the bar goes ten seconds after it came, was touched or was let go', async () => {
  await Promise.all([
    async () => {
      const page = await open()
      await page.waitForTimeout(9000)
      await stays(page, 'it went too early')
      ten(await rests(page))
      await page.close()
    },
    async () => {
      const page = await open()
      await page.waitForTimeout(6000)
      await page.evaluate(() => ((window as unknown as Seen).used = performance.now()))
      await page.touchscreen.tap(1280, 26)
      await page.waitForTimeout(6000)
      await stays(page, 'it was touched in between')
      ten(await rests(page))
      await page.close()
    },
    async () => {
      const held = await open()
      const session = await held.context().newCDPSession(held)
      await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: 1280, y: 30 }] })
      await held.waitForTimeout(11_500)
      await stays(held, 'a finger holds it')
      await held.evaluate(() => ((window as unknown as Seen).used = performance.now()))
      await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
      ten(await rests(held))
      await held.close()
    },
  ].map((one) => one()))
})
