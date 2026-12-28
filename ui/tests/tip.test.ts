// A tooltip goes with what it speaks of, however that goes: by the way back, by a menu that closes, or by what agents do.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Locator, Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

async function on(address: string, look: (page: Page, tip: Locator) => Promise<void>, more: object = {}) {
  const context = await site.browser.newContext({ viewport: { width: 1400, height: 900 }, reducedMotion: 'reduce', ...more })
  try {
    const page = await context.newPage()
    page.setDefaultTimeout(5000)
    const wrong: string[] = []
    page.on('pageerror', (e) => wrong.push(e.message))
    await page.goto(site.url + address)
    await page.locator('main .place > *').first().waitFor({ state: 'attached' })
    await page.waitForTimeout(800)
    await look(page, page.getByRole('tooltip'))
    assert.deepEqual(wrong, [])
  } finally {
    await context.close()
  }
}
const gone = (tip: Locator) => tip.waitFor({ state: 'hidden', timeout: 1500 })

for (const view of ['tasks', 'graph'])
  test(`${view}: back takes the row in the detail, and its tooltip with it`, () =>
    on(`#/${view}?project=harbour`, async (page, tip) => {
      await page.evaluate(() => void (location.hash += '&way=task:p-8wq2r'))
      const told = page.locator('.panel [data-tip]:not(.tools *)').first()
      await told.hover()
      await tip.waitFor()
      await page.goBack()
      await page.locator('.panel').waitFor({ state: 'detached' })
      await gone(tip)
    }))

test('the view changes by a key, and the tooltip of a row in it goes', () =>
  on('#/tasks?project=harbour', async (page, tip) => {
    await page.locator('.task [data-tip]').first().hover()
    await tip.waitFor()
    await page.keyboard.press('8')
    await page.waitForURL(/#\/memories/)
    await gone(tip)
  }))

for (const [what, address, over] of [['the picture of all tasks', '#/tasks?project=harbour', '.mass canvas'], ['a node of the graph', '#/graph?project=harbour', 'canvas[role=application]']] as const)
  test(`${what}: what is drawn there tells its title, and that goes with the picture`, () =>
    on('#/start', async (page, tip) => {
      await page.evaluate((address) => void (location.hash = address), address)
      const picture = page.locator(over).first()
      await picture.waitFor()
      await page.waitForTimeout(900)
      // In the graph the arrow keys go from node to node.
      if (over.includes('application')) await picture.focus(), await page.keyboard.press('ArrowRight')
      else await picture.hover({ position: { x: 6, y: 6 } })
      await tip.waitFor()
      await page.goBack()
      await page.waitForURL(/#\/start/)
      await gone(tip)
    }))

test('the times of the calls, gone through by key, take their tooltip along', () =>
  on('#/start', async (page, tip) => {
    await page.evaluate(() => void (location.hash = '#/history'))
    await page.locator('.times svg').focus()
    await page.locator('.times rect[data-tip]').first().waitFor()
    await page.keyboard.press('ArrowLeft')
    await tip.waitFor()
    await page.goBack()
    await gone(tip)
  }))

test('a row that agents take away takes its tooltip along, under a hand that is still', () =>
  on('#/tasks?project=harbour', async (page, tip) => {
    const row = page.locator('.task [data-tip]').first()
    await row.hover()
    await tip.waitFor()
    await row.evaluate((one) => one.closest('.hold')!.remove())
    await gone(tip)
  }))

test('phone: back closes the side sheet, and the tooltip of a part of it goes too', () =>
  on('#/history', async (page, tip) => {
    await page.getByRole('button', { name: 'Parts of History' }).tap()
    // A long name says itself whole under a finger that stays.
    await page.locator('#side .part').first().evaluate((part) => part.setAttribute('data-tip', 'All of it'))
    const { x, y, width, height } = (await page.locator('#side .part').first().boundingBox())!
    const cdp = await page.context().newCDPSession(page)
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: x + width / 2, y: y + height / 2 }] })
    await tip.waitFor()
    await page.goBack()
    await gone(tip)
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  }, { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true }))
