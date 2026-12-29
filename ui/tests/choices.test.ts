// Measure the words themselves. A centred row of a glyph, a name and a count can still leave the name off centre.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser, type Locator } from 'playwright-core'
import { pagesNow } from './pages.ts'
import { still, STILL } from './still.ts'

let browser: Browser
let dist: string
before(async () => {
  dist = await pagesNow('choices')
  browser = await chromium.launch({ channel: 'chrome', headless: true })
})
after(() => browser?.close())

const measure = (buttons: Locator) => buttons.evaluateAll((all) => all.map((button) => {
  const { x, y, width, height } = button.getBoundingClientRect()
  const word = button.querySelector('.name, span:not([aria-hidden])') ??
    [...button.childNodes].find((node) => node.nodeType === Node.TEXT_NODE && node.textContent!.trim())!
  const range = document.createRange()
  range.selectNodeContents(word)
  const label = range.getBoundingClientRect()
  return { x, y, width, height, text: word.textContent, offset: label.x + label.width / 2 - x - width / 2 }
}))

async function check(buttons: Locator, next = buttons.last()) {
  const before = await measure(buttons)
  assert.ok(before.length > 1, String(buttons))
  const { width, height, y } = before[0]
  for (const one of before) {
    assert.deepEqual([one.width, one.height, one.y], [width, height, y], one.text!)
    assert.ok(Math.abs(one.offset) <= 1, JSON.stringify(one))
  }
  const was = await next.getAttribute('aria-pressed')
  await next.click()
  assert.notEqual(await next.getAttribute('aria-pressed'), was)
  assert.deepEqual((await measure(buttons)).map((one) => one.width), before.map(() => width))
}

for (const [width, height] of [[1920, 1080], [2560, 720], [390, 844]])
  for (const theme of ['dark', 'light'] as const)
    test(`${width} ${theme}: choices keep their size and their words in the middle`, async () => {
      const phone = width === 390
      const { page, go, close, wrong } = await still(browser, dist, { viewport: { width, height }, hasTouch: phone, isMobile: phone }, theme, 'http://127.0.0.1/')
      try {
        for (const name of ['tasks, board', 'agents', 'history', 'graph', 'objects'] as const) {
          await go(STILL[name])
          if (phone && (name === 'graph' || name === 'objects')) await page.locator('[popovertarget=side]').click()
          if (name === 'graph') await check(page.locator('[aria-label="Root epic"] button'))
          const states = page.locator('.states button')
          await check(states)
          const before = await measure(states)
          await states.locator('b').evaluateAll((all) => all.forEach((b) => b.textContent = '12,345'))
          assert.deepEqual(await measure(states), before)
        }
        for (const name of ['start', 'progress', 'usage'] as const) {
          await go(STILL[name])
          if (name === 'usage') {
            const ranges = page.locator('.tokens header button[aria-pressed]')
            await check(ranges, ranges.first()) // The sample has fewer than thirty days.
          }
          const keys = page.locator('.key:has(button)')
          assert.equal(await keys.count(), name === 'usage' ? 1 : 2)
          for (const key of await keys.all()) await check(key.locator('button'))
        }
        const links = ['192.0.2.1', '198.51.100.100'].map((address) => ({ address, url: 'http://' + address, qr: { side: 33, path: 'M0 0h7v7h-7z' } }))
        await page.route('**/api/network', (route) => route.fulfill({ json: { listen: 'all', links } }))
        await go(STILL.start)
        if (phone) await page.getByRole('button', { name: 'More' }).click()
        await page.getByRole('button', { name: 'Network: All' }).click()
        await check(page.locator('.addresses button'))

        await page.route('**/api/boards', (route) => route.fulfill({ json: { boards: [{ id: 'aa', name: 'Harbour', cards: null, shelf: [] }] } }))
        await go('#/board/aa')
        await page.getByRole('button', { name: 'Arrange', exact: true }).click()
        await page.locator('[popovertarget=size]').click()
        await check(page.locator('#size .more button'))
        await page.locator('#size .row', { hasText: 'Full HD' }).click()
        await check(page.locator('[aria-label="How it stands"] button'))
        // A plugin can have several groups. They share the widest label even across a line break.
        await page.evaluate(() => {
          const line = document.createElement('praetorium-filters')
          for (const words of [['All', 'Warnings', 'Errors'], ['Service', 'Stream']]) {
            const group = line.appendChild(document.createElement('div'))
            group.className = 'choices'
            for (const word of words) {
              const button = group.appendChild(document.createElement('button'))
              button.className = 'pill'
              button.appendChild(document.createElement('span')).textContent = word
              button.setAttribute('aria-pressed', 'false')
              button.onclick = () => button.setAttribute('aria-pressed', 'true')
            }
          }
          document.querySelector('#app')!.replaceChildren(line)
        })
        const groups = page.locator('praetorium-filters .choices')
        await groups.last().waitFor()
        for (const group of await groups.all()) await check(group.locator('button'))
        const [a, b, c, d] = await measure(groups.locator('button'))
        assert.deepEqual([d.width, d.height], [a.width, a.height])
        if (phone) assert.ok(d.y >= a.y + a.height)
        else assert.ok(d.y === a.y && d.x - c.x > b.x - a.x)
        assert.deepEqual(wrong, [])
      } finally {
        await close()
      }
    })
