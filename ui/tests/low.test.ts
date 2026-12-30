import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser } from 'playwright-core'
import { pagesNow } from './pages.ts'
import { still } from './still.ts'

let browser: Browser
let dist: string
before(async () => {
  dist = await pagesNow('low')
  browser = await chromium.launch({ channel: 'chrome', headless: true })
})
after(() => browser?.close())

for (const [width, height] of [[840, 344], [300, 240]])
  test(`Tasks at ${width} by ${height} with a mouse leaves room to open a task`, async () => {
    const { page, go, wrong, close } = await still(browser, dist, { viewport: { width, height } }, 'dark')
    try {
      await page.route('**/api/boards*', (route) => route.fulfill({ json: { boards: [] } }))
      await go('#/tasks?project=all&hide=claimed,waiting,completed&board=card/today')
      const high = await page.locator('.column .rows').first().evaluate((list) => list.clientHeight)
      assert.ok(high >= 44, `list is ${high} high`)
      const first = page.locator('.column .task').first()
      assert.ok(await first.locator('.title').evaluate((title) => title.clientWidth > 70))
      await first.click({ timeout: 4000 })
      await page.locator('.panel .inner').waitFor({ timeout: 4000 })
      assert.deepEqual(wrong, [])
    } finally {
      await close()
    }
  })
