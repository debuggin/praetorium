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

test('a phone on its side can read all six cards of a new board', async () => {
  const { page, go, wrong, close } = await still(browser, dist, {
    viewport: { width: 844, height: 390 }, hasTouch: true, isMobile: true,
  }, 'dark')
  try {
    const boards = [{ id: '70da7', name: 'Quay', cards: null, shelf: [] }]
    await page.route('**/api/boards*', (route) => route.fulfill({ json: { boards } }))
    await go('#/board/70da7')
    const tiles = page.locator('.cards .tile')
    assert.equal(await tiles.count(), 6)
    for (const label of ['Ready', 'Assigned', 'Finished', 'Opened']) {
      const lines = await tiles.getByText(label).first().evaluate((element, word) => {
        const text = [...element.childNodes].find((node) => node.textContent?.trim() === word)
        if (!text) return 0
        const range = document.createRange()
        range.selectNodeContents(text)
        return range.getClientRects().length
      }, label)
      assert.equal(lines, 1, label)
    }
    for (const tile of await tiles.all()) {
      await tile.scrollIntoViewIfNeeded()
      assert.ok(await tile.evaluate((el) => {
        const box = el.getBoundingClientRect()
        return box.width >= 250 && box.top < innerHeight && box.bottom > 0
      }))
    }
    await page.locator('.tile.queue a.pill').first().tap({ timeout: 4000 })
    await page.locator('.column .rows').first().waitFor({ timeout: 4000 })
    assert.deepEqual(wrong, [])
  } finally {
    await close()
  }
})
