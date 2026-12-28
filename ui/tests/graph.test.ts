// The graphs on a phone, on as much as in real work: near enough to read, from above to below, with the chosen thing in a
// sheet from below, and every follower within reach however many there are.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser, type Page } from 'playwright-core'
import { pagesNow } from './pages.ts'
import { items, still, STILL } from './still.ts'

let browser: Browser
let dist: string
before(async () => {
  dist = await pagesNow('graph')
  browser = await chromium.launch({ channel: 'chrome', headless: true })
})
after(() => browser?.close())

const open = items.filter(({ state }) => !['completed', 'closed'].includes(state))
const followers = (id: string) => open.filter((item) => item.needs.includes(id))
const hub = open.toSorted((a, b) => followers(b.id).length - followers(a.id).length)[0]

for (const [width, height] of [[390, 844], [360, 740], [844, 390]]) {
  const on = (name: string, address: string, look: (page: Page) => Promise<void>) =>
    test(`${width} by ${height}: ${name}`, async () => {
      const { page, wrong, go, close } = await still(browser, dist, { viewport: { width, height }, isMobile: true, hasTouch: true }, 'dark')
      try {
        await go(address)
        await look(page)
        assert.deepEqual(wrong, [])
      } finally {
        await close()
      }
    })
  const sheet = (page: Page) => page.getByLabel('The chosen one')

  on('the twentieth follower is reached by the sheet, and the way back leads to where one was', `${STILL.graph}&way=task:${hub.id}`, async (page) => {
    assert.ok(followers(hub.id).length > 30)
    const rows = sheet(page).locator('.row', { hasText: followers(hub.id)[19].title })
    await rows.first().scrollIntoViewIfNeeded()
    await rows.first().tap()
    await page.waitForFunction((hub) => !location.hash.endsWith(hub), hub.id)
    assert.ok(followers(hub.id).some(({ id }) => page.url().endsWith(`way=task:${id}`)))
    await page.goBack()
    assert.ok(page.url().endsWith(`way=task:${hub.id}`))
    await sheet(page).getByText(hub.title).waitFor()
  })

  on('a button of the sheet opens the whole, and another one closes it', `${STILL.graph}&way=task:${hub.id}`, async (page) => {
    await sheet(page).getByRole('button', { name: 'Open' }).tap()
    await page.locator('.panel').waitFor()
    await page.goBack()
    await page.locator('.panel').waitFor({ state: 'detached' })
    await sheet(page).getByRole('button', { name: 'Close' }).tap()
    await sheet(page).waitFor({ state: 'detached' })
  })

  on('among the objects a thing that is tapped in the sheet opens its own links', `${STILL.objects}&way=${STILL.objects.split('from=')[1]}`, async (page) => {
    await sheet(page).getByText('It belongs to').waitFor()
    const epic = sheet(page).locator('.row').first()
    const name = (await epic.innerText()).trim()
    await epic.tap()
    await sheet(page).getByRole('heading', { name }).waitFor()
    await sheet(page).getByText('What belongs to it').waitFor()
    assert.match(page.url(), /open=task/)
  })
}

test('the small map has the states that are told after the graph was laid out', async () => {
  const map = async (late: boolean) => {
    const { page, go, close } = await still(browser, dist, { viewport: { width: 1366, height: 900 } }, 'dark')
    try {
      if (late) await page.route('**/api/agents*', async (route) => (await new Promise((done) => setTimeout(done, 1200)), route.fallback()))
      await go(STILL.objects)
      await page.waitForTimeout(1500)
      return await page.locator('canvas.map').evaluate((canvas: HTMLCanvasElement) => canvas.toDataURL())
    } finally {
      await close()
    }
  }
  assert.ok((await map(true)) === (await map(false)), 'the same picture, whichever came first')
})
