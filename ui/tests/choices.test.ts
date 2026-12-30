// A state centres its icon, word and count together. Other groups centre the word.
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
  const icon = button.querySelector('svg')?.getBoundingClientRect()
  const count = button.querySelector('b')?.getBoundingClientRect()
  const middle = icon && count ? (icon.left + count.right) / 2 : label.x + label.width / 2
  return { x, y, width, height, text: word.textContent, offset: middle - x - width / 2, gap: icon && count ? label.left - icon.right : 0 }
}))

async function check(buttons: Locator, next = buttons.last()) {
  const before = await measure(buttons)
  assert.ok(before.length > 1, String(buttons))
  const { width, height, y } = before[0]
  for (const one of before) {
    assert.deepEqual([one.width, one.height, one.y], [width, height, y], one.text!)
    assert.ok(Math.abs(one.offset) <= 1, JSON.stringify(one))
    assert.ok(one.gap >= 0 && one.gap <= 7, JSON.stringify(one))
  }
  const was = await next.getAttribute('aria-pressed')
  await next.click()
  assert.notEqual(await next.getAttribute('aria-pressed'), was)
  assert.deepEqual((await measure(buttons)).map((one) => one.width), before.map(() => width))
}

for (const [width, height] of [[1920, 1080], [2560, 720], [390, 844], [360, 800]])
  for (const theme of ['dark', 'light'] as const)
    test(`${width} ${theme}: choices keep their size and their words in the middle`, async () => {
      const phone = width <= 390
      const { page, go, close, wrong } = await still(browser, dist, { viewport: { width, height }, hasTouch: phone, isMobile: phone }, theme, 'http://127.0.0.1/')
      try {
        for (const name of ['tasks, board', 'agents', 'history', 'graph', 'objects'] as const) {
          await go(STILL[name])
          if (phone && (name === 'graph' || name === 'objects')) await page.locator('[popovertarget=side]').click()
          if (name === 'graph') await check(page.locator('[aria-label="Root epic"] button'))
          const states = page.locator('.states button')
          if (phone && (name === 'tasks, board' || name === 'agents' || name === 'history')) {
            const edge = await page.locator('.states').evaluate(el => el.getBoundingClientRect().right)
            const buttons = await measure(states)
            assert.ok(buttons.some(b => b.x < edge && b.x + b.width > edge), name + ' shows that the strip continues')
          }
          if (name === 'tasks, board') {
            const paths = await states.locator('svg').evaluateAll(all => all.map(svg => {
              if (svg.clientWidth < 14 || svg.getAttribute('viewBox') !== '0 0 20 20') return null
              return svg.querySelector('path')?.getAttribute('d')
            }))
            assert.ok(paths.every(Boolean))
            assert.equal(new Set(paths).size, 5)
            assert.deepEqual(await page.locator('.column h2 > svg path').evaluateAll(all => all.map(p => p.getAttribute('d'))), paths)
          }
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
          for (const key of await keys.all()) {
            const fits = await key.evaluate(el => [el, ...el.querySelectorAll('*')].every(part => part.scrollWidth <= part.clientWidth))
            assert.ok(fits, await key.innerText())
            const label = key.locator('button').last()
            const was = await label.getAttribute('aria-pressed')
            await label.click()
            assert.notEqual(await label.getAttribute('aria-pressed'), was)
          }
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
        for (const name of ['Lay out for Full HD monitor', 'Landscape', 'Portrait', 'Auto', 'Add card', 'Cancel', 'Done']) {
          const button = page.getByRole('button', { name, exact: true })
          const box = (await button.boundingBox())!
          assert.ok(box.x >= 0 && box.x + box.width <= width && box.width >= 44, name + ' ' + JSON.stringify(box))
        }
        // A plugin can have several groups. They share the widest label even across a line break.
        await page.evaluate(() => {
          const line = document.createElement('praetorium-filters')
          for (const words of [['15 min', '1 hour', '6 hours', '24 hours', '7 days'], ['All', 'Warnings', 'Errors'], ['Service', 'Stream']]) {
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
        // The fixture's clock controls animation frames, but the browser delivers ResizeObserver.
        const laidOut = (previous = '') => page.waitForFunction((old) =>
          document.querySelector<HTMLElement>('praetorium-filters')!.style.getPropertyValue('--widest') !== old, previous)
        await laidOut()
        const groups = page.locator('praetorium-filters .choices')
        assert.equal(await groups.count(), 3)
        for (const group of await groups.all()) await check(group.locator('button'))
        const buttons = groups.locator('button')
        const all = await measure(buttons)
        const [a, b] = all
        for (const one of all) assert.deepEqual([one.width, one.height], [a.width, a.height])
        for (const i of [5, 8]) {
          const previous = all[i - 1], next = all[i]
          if (phone) assert.ok(next.y >= previous.y + previous.height)
          else {
            assert.equal(next.y, previous.y)
            assert.equal(next.x - previous.x - previous.width, 40)
            assert.ok(next.x - previous.x > b.x - a.x)
          }
        }
        // A changed label and a scaled board still use the full width of the widest word.
        const previous = await page.locator('praetorium-filters').evaluate((line) => {
          line.style.transform = 'scale(0.75)'
          line.querySelector('span')!.textContent = 'Last fifteen minutes'
          return line.style.getPropertyValue('--widest')
        })
        await laidOut(previous)
        const changed = await measure(buttons)
        assert.ok(changed[0].width > a.width)
        for (const one of changed) assert.equal(one.width, changed[0].width)
        assert.deepEqual(wrong, [])
      } finally {
        await close()
      }
    })
