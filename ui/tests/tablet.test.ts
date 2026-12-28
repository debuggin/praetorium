// Tablets, upright and on their side: what a tooltip tells a mouse, and what a finger could not read, stands there itself.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser, type Page } from 'playwright-core'
import { pagesNow } from './pages.ts'
import { still, STILL } from './still.ts'

let browser: Browser
let dist: string
before(async () => {
  dist = await pagesNow('tablet')
  browser = await chromium.launch({ channel: 'chrome', headless: true })
})
after(() => browser?.close())

/** The texts of these that are cut at their right or below. */
const cut = (page: Page, which: string) =>
  page.locator(which).evaluateAll((all) => all.filter((one) => one.checkVisibility() && (one.scrollWidth > one.clientWidth + 1 || one.scrollHeight > one.clientHeight + 2)).map((one) => one.textContent))

for (const [width, height] of [[820, 1180], [1180, 820]]) {
  const on = (name: string, address: string, look: (page: Page) => Promise<void>) =>
    test(`${width} by ${height}: ${name}`, async () => {
      const { page, wrong, go, close } = await still(browser, dist, { viewport: { width, height }, isMobile: true, hasTouch: true })
      try {
        await go(address)
        await look(page)
        assert.deepEqual(wrong, [])
      } finally {
        await close()
      }
    })
  on('Start has the titles of its items whole', STILL.start, async (page) => {
    assert.ok((await page.locator('.start .task .title').count()) > 10)
    assert.deepEqual(await cut(page, '.start .task .title'), [])
  })
  on('the rows of agents stand apart, and how long each is silent is whole', STILL.agents, async (page) => {
    assert.deepEqual(await cut(page, '.agent .last .cut'), [])
    const rows = await page.locator('.agent').evaluateAll((all) =>
      all.slice(0, 12).map((row) => {
        const words = [...row.querySelectorAll('.two > *')].filter((one) => one.checkVisibility()).map((one) => one.getBoundingClientRect())
        return { top: Math.min(...words.map((one) => one.top)), bottom: Math.max(...words.map((one) => one.bottom)) }
      }),
    )
    const near = rows.slice(1).map((row, n) => row.top - rows[n].bottom).filter((apart) => apart < 15)
    assert.deepEqual(near, [])
  })
  on('each epic in the strip has room for its name', STILL['tasks, tree'], async (page) => {
    const [own, all] = await page.locator('.mass').evaluate((one) => [one.clientWidth, one.scrollWidth])
    assert.ok(all > own * 2, `${all} in ${own}`)
  })
  on('the names of the links between the kinds are whole', STILL.objects, async (page) => {
    const beyond = await page.locator('aside .link').evaluateAll((all) => all.filter((one) => one.getBoundingClientRect().right > one.closest('aside')!.getBoundingClientRect().right).map((one) => one.textContent))
    assert.equal(await page.locator('aside .link').count(), 8)
    assert.deepEqual(beyond, [])
  })
  for (const name of ['code', 'a function'] as const)
    on(`${name}: a long line goes on in the next one`, STILL[name], async (page) => {
      assert.ok((await page.locator('pre .line').count()) > 4)
      assert.deepEqual(await cut(page, 'pre'), [])
    })
}
