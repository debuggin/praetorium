// A text that is cut after some lines ends there: below the line that says "..." none comes any more, however high the
// row is by what stands beside the text.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser } from 'playwright-core'
import { pagesNow } from './pages.ts'
import { still, STILL } from './still.ts'

let browser: Browser
let dist: string
before(async () => {
  dist = await pagesNow('lines')
  browser = await chromium.launch({ channel: 'chrome', headless: true })
})
after(() => browser?.close())

const LONG = 'No ticket is sold for a day that is over, whoever asks for it and however good the reason is. '.repeat(14)

for (const [width, height] of [[1010, 660], [390, 844]])
  test(`${width}: the panel heading stays behind its tools as the agent scrolls`, async () => {
    const phone = width === 390
    const { page, go, close } = await still(browser, dist, { viewport: { width, height }, hasTouch: phone, isMobile: phone }, 'dark', 'http://127.0.0.1/')
    try {
      await go(STILL['an agent'])
      const inner = page.locator('.panel .inner')
      await inner.locator('.task').first().evaluate(row => row.scrollIntoView())
      assert.ok(await inner.evaluate(el => el.scrollTop > 0))
      const bar = (await inner.locator('header > .bar').first().boundingBox())!
      const tools = (await page.locator('.panel .tools').boundingBox())!
      assert.ok(bar.y <= tools.y && bar.y + bar.height >= tools.y + tools.height, JSON.stringify({ bar, tools }))
    } finally {
      await close()
    }
  })

for (const [width, height, phone] of [[2560, 1300], [1600, 900], [1000, 900], [390, 844, true]] as const)
  test(`${width} by ${height}: no line is seen below the last one of a text that is cut`, async () => {
    const { page, wrong, go, close } = await still(browser, dist, { viewport: { width, height }, isMobile: !!phone, hasTouch: !!phone }, 'dark')
    try {
      // Every text is longer than its lines, and each memory has all the facts there are.
      await page.route('**/api/memories/find?*', async (route) => {
        await route.fulfill({ json: Array.from({ length: 6 }, (_, n) => ({ id: `t-l0ng${n}`, place: 'harbour and all its piers', text: LONG, near: 0.71 })) })
      })
      const found: string[] = []
      let cut = 0
      for (const [name, address] of Object.entries(STILL)) {
        await go(address)
        const all = await page.evaluate((long) => {
          // Measure even the rows below the fold. With content-visibility: auto, reading each
          // offscreen range forces a separate layout. Lay them all out together.
          document.head.appendChild(document.createElement('style')).textContent = '#app .row, #app .branch { content-visibility: visible }'
          const texts = [...document.querySelectorAll<HTMLElement>('.lines')].filter((one) => getComputedStyle(one).webkitLineClamp !== 'none' && one.checkVisibility())
          for (const one of texts) one.textContent = long
          // What stands beside it may need more lines than the text has. Read all styles before changing any.
          const rows = [...new Set(texts.map((one) => one.parentElement!))].filter((row) => {
            const { display } = getComputedStyle(row)
            return display.includes('grid') || display.includes('flex')
          })
          for (const row of rows) row.style.minHeight = '400px'
          return texts.map((one) => {
            const range = document.createRange()
            range.selectNodeContents(one)
            const box = one.getBoundingClientRect()
            const tops = new Set([...range.getClientRects()].filter((line) => line.top + line.height / 2 < box.bottom).map((line) => Math.round(line.top)))
            return { seen: tops.size, most: Number(getComputedStyle(one).webkitLineClamp), what: `${one.parentElement!.className.replace(/ ?svelte-\w+/g, '')} > ${one.className.replace(/ ?svelte-\w+/g, '')}` }
          })
        }, LONG)
        cut += all.length
        for (const { seen, most, what } of all) if (seen > most) found.push(`${name}: ${what}, ${seen} lines of ${most}`)
      }
      assert.ok(cut > 50, `${cut} texts`)
      assert.deepEqual([...new Set(found)], [])
      assert.deepEqual(wrong, [])
    } finally {
      await close()
    }
  })
