// The box of the network: the address stands there once, also where the machine has several, and the code evenly within its
// box; on a phone it is as wide as the page.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser } from 'playwright-core'
import { pagesNow } from './pages.ts'
import { still } from './still.ts'

let browser: Browser
let dist: string
before(async () => {
  dist = await pagesNow('network')
  // With the scroll bars that a mouse needs, which take their room from what they stand beside.
  browser = await chromium.launch({ channel: 'chrome', headless: true, ignoreDefaultArgs: ['--hide-scrollbars'] })
})
after(() => browser?.close())

const links = ['192.0.2.34', '198.51.100.1'].map((address, n) => ({ address, url: `http://${address}:8790/?key=0123456789abcdef`, qr: { side: 33, path: `M${n} 0h7v7h-7z` } })) // gitleaks:allow, a made-up key for this test

for (const [width, height] of [[1920, 950], [1366, 480], [1000, 400], [390, 844], [360, 740], [844, 390]])
  test(`${width} by ${height}: one address, one code in the middle, and all buttons within reach`, async () => {
    const phone = Math.min(width, height) < 400 && width < 900
    // Only the machine itself sees the box.
    const host = phone ? '[::1]' : '127.0.0.1'
    const { page, wrong, go, close } = await still(browser, dist, { viewport: { width, height }, isMobile: phone, hasTouch: phone }, 'dark', `http://${host}/`)
    try {
      await page.route('**/api/network', (route) => route.fulfill({ json: { listen: 'all', wrong: null, links } }))
      await go('#/start')
      if (phone) await page.getByRole('button', { name: 'More' }).click()
      await page.getByRole('button', { name: 'Network: All' }).click()
      const box = page.locator('#network')
      const shown = async () => (await box.innerText()).match(/http:\/\/\S+/g)
      assert.deepEqual(await shown(), [links[0].url])
      const [menu, code] = [(await box.boundingBox())!, (await box.locator('.qr').boundingBox())!]
      const [left, right] = [code.x - menu.x, menu.x + menu.width - code.x - code.width]
      if (width > height && phone) assert.ok(Math.abs(code.y - (height - code.y - code.height)) < 2 && Math.abs(code.width - code.height) < 2 && code.height > height - 40, JSON.stringify(code))
      else assert.ok(Math.abs(left - right) < 1, `${left} at the left, ${right} at the right`)
      if (width < height) assert.ok(code.width === width - 32 && Math.abs(code.height - code.width) < 1)
      await box.getByRole('button', { name: links[1].address, exact: true }).click()
      assert.deepEqual(await shown(), [links[1].url])
      assert.equal(await box.locator('.qr path').getAttribute('d'), links[1].qr.path)
      for (const name of ['Forget all devices', 'Loopback', 'All']) {
        const button = box.getByRole('button', { name: name === 'Forget all devices' ? name : new RegExp(`^${name}`) })
        await button.scrollIntoViewIfNeeded()
        await button.click({ trial: true })
      }
      if (phone) {
        await box.getByRole('button', { name: 'Close' }).click()
        assert.equal(await box.isVisible(), false)
      }
      assert.deepEqual(wrong, [])
    } finally {
      await close()
    }
  })
