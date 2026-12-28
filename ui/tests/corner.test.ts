// What the buttons in the corner open floats within the corner of the page: as far from the left edge of its card as from the
// lower one, and on a ground of its own.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser, type Locator } from 'playwright-core'
import { pagesNow } from './pages.ts'
import { still, STILL } from './still.ts'

let browser: Browser
let dist: string
before(async () => {
  dist = await pagesNow('corner')
  browser = await chromium.launch({ channel: 'chrome', headless: true, ignoreDefaultArgs: ['--hide-scrollbars'] })
})
after(() => browser?.close())

const links = ['192.0.2.34', '198.51.100.1'].map((address, n) => ({ address, url: `http://${address}:8790/?key=0123456789abcdef`, qr: { side: 33, path: `M${n} 0h7v7h-7z` } })) // gitleaks:allow, a made-up key for this test

for (const theme of ['dark', 'light'] as const)
  for (const [width, height] of [[1920, 950], [1366, 768], [1366, 480], [700, 600], [390, 844], [844, 390]])
    test(`${width} by ${height}, ${theme}: each panel floats evenly within the corner of the page`, async () => {
      const phone = Math.min(width, height) < 400
      const { page, wrong, go, close } = await still(browser, dist, { viewport: { width, height }, isMobile: phone, hasTouch: phone }, theme, 'http://127.0.0.1/')
      const corner = async (of: Locator) => {
        const box = (await of.boundingBox())!
        return { left: box.x, right: width - box.x - box.width, below: height - box.y - box.height }
      }
      try {
        await page.route('**/api/network', (route) => route.fulfill({ json: { listen: 'all', wrong: null, links } }))
        await go(STILL.agents)
        // Without the side bar the card of the page stands in the corner itself.
        if (!phone) await page.locator('nav .way[aria-current]').click()
        const card = page.locator('.bench')
        await page.waitForFunction((folded) => !folded || !document.querySelector('aside')?.checkVisibility(), !phone)
        await page.waitForTimeout(500)
        const want = await corner(card)
        if (phone) {
          await page.getByRole('button', { name: 'More', exact: true }).click()
          const { left, below } = await corner(page.locator('#more'))
          // On its side it begins at the upper edge and is only as high as what is in it.
          assert.deepEqual({ left, below: width < height ? below : want.below }, { left: want.left, below: want.below }, 'more')
        }
        // The network has a page of its own on a phone.
        const panels = await page.locator('.menu').evaluateAll((all) => all.map((one) => one.id))
        assert.deepEqual(panels, ['network', 'light'])
        for (const id of panels.filter((id) => !phone || id !== 'network')) {
          await page.locator(`button[popovertarget="${id}"]`).first().click()
          await page.waitForTimeout(100)
          const is = await corner(page.locator(`#${id}`))
          assert.equal(is.below - want.below, 24, id)
          // Upright a phone has these buttons at the right.
          assert.equal(width < 641 ? is.right - want.right : is.left - want.left, 24, id)
          const ground = (of: string) => page.locator(of).first().evaluate((one) => getComputedStyle(one).backgroundColor)
          assert.notEqual(await ground(`#${id}`), await ground('.bench'), id)
          assert.notEqual(await ground(`#${id} .row[aria-current]`), await ground(`#${id}`), id)
          await page.keyboard.press('Escape')
        }
        assert.deepEqual(wrong, [])
      } finally {
        await close()
      }
    })
