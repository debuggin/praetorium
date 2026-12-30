// The signs at the end of a row, pin and copy: of one size, apart from each other and from those of the next rows, and over
// no word, in every list and on every kind of screen.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser, type Page } from 'playwright-core'
import { many } from './many.ts'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
let both: Browser
before(async () => {
  site = await praetorium()
  // A machine with a mouse and a screen that is touched: the mouse comes first (4), a finger is there as well (2).
  const { PRAETORIUM_BROWSER: executablePath } = process.env
  both = await chromium.launch({ ...(executablePath ? { executablePath } : { channel: 'chrome' }), headless: true, args: ['--blink-settings=primaryPointerType=4,availablePointerTypes=6'] })
})
after(async () => {
  await both?.close()
  await site?.stop()
})

const views = ['tasks', 'tasks?as=tree', 'agents', 'history', 'memories', 'usage', 'start', 'tasks?way=task:p-5tb8e']
const items = many(Date.now(), 500)

/** What is wrong with the signs that are in sight, and the sizes they have. */
const look = (page: Page) => page.evaluate(() => {
  type Box = { left: number; right: number; top: number; bottom: number }
  const wrong: string[] = []
  const meet = (a: Box, b: Box, by = 0.5) => a.left < b.right - by && b.left < a.right - by && a.top < b.bottom - by && b.top < a.bottom - by
  /** What is seen of it in its list. */
  const seen = (one: Element): Box | null => {
    if (!one.checkVisibility({ visibilityProperty: true })) return null
    let { left, right, top, bottom } = one.getBoundingClientRect()
    for (let above = one.parentElement; above; above = above.parentElement) {
      if (!/auto|scroll|hidden|clip/.test(getComputedStyle(above).overflowY)) continue
      const box = above.getBoundingClientRect()
      ;[top, bottom] = [Math.max(top, box.top), Math.min(bottom, box.bottom)]
      // A column that runs on beside the others is cut off where its board ends.
      ;[left, right] = [Math.max(left, box.left), Math.min(right, box.right)]
    }
    return bottom - top > 1 && top < innerHeight && right - left > 1 ? { left, right, top, bottom } : null
  }
  /** The part that has a colour. */
  const drawn = (one: Element, box: Box): Box => {
    const air = parseFloat(getComputedStyle(one).borderTopWidth)
    return { left: box.left + air, right: box.right - air, top: box.top + air, bottom: box.bottom - air }
  }
  const signs = [...document.querySelectorAll('.copy, .pin')].flatMap((one) => { const box = seen(one); return box ? [{ one, box }] : [] })
  const name = ({ one, box }: (typeof signs)[number]) => `${one.className.split(' ')[0]} at ${Math.round(box.left)}, ${Math.round(box.top)}`
  signs.forEach((a, n) => signs.slice(n + 1).forEach((b) => meet(a.box, b.box) && wrong.push(`${name(a)} over ${name(b)}`)))
  const inRows = signs.filter(({ one }) => one.parentElement!.matches('.hold'))
  const sizes = new Set(inRows.map(({ one }) => { const { width, height } = one.getBoundingClientRect(); return `${Math.round(width)} by ${Math.round(height)}` }))
  inRows.forEach((a, n) => inRows.slice(n + 1).forEach((b) => {
    const [p, q] = [drawn(a.one, a.box), drawn(b.one, b.box)]
    if (meet({ left: p.left - 0.5, right: p.right + 0.5, top: p.top - 0.5, bottom: p.bottom + 0.5 }, q, 0)) wrong.push(`${name(a)} touches ${name(b)}`)
  }))
  for (const { one, box } of inRows) {
    const walk = document.createTreeWalker(one.parentElement!.querySelector(':scope > .row')!, NodeFilter.SHOW_TEXT)
    for (let text = walk.nextNode(); text; text = walk.nextNode()) {
      const range = document.createRange()
      range.selectNodeContents(text)
      // The end that is cut off is not there.
      let within: Element = text.parentElement!
      while (!within.matches('.row') && getComputedStyle(within).overflowX === 'visible') within = within.parentElement!
      const cut = within.getBoundingClientRect()
      for (const { left, right, top, bottom } of range.getClientRects())
        if (meet({ left, right: Math.min(right, cut.right), top, bottom: Math.min(bottom, cut.bottom) }, box, 1)) wrong.push(`${name({ one, box })} over "${text.textContent}"`)
    }
  }
  return { wrong: wrong.slice(0, 5), sizes: [...sizes], pins: inRows.filter(({ one }) => one.matches('.pin')).length, copies: inRows.length }
})

for (const { what, width, height, finger, mouse, board, size } of [
  { what: 'opened from a board, with a mouse there too', width: 2560, height: 720, finger: false, mouse: true, board: true, size: '44 by 44' },
  { what: 'opened from a board, by finger alone', width: 2560, height: 720, finger: true, mouse: false, board: true, size: '44 by 44' },
  { what: 'an ordinary window with mouse and finger', width: 1900, height: 1000, finger: false, mouse: true, board: false, size: '30 by 26' },
  { what: 'a tablet', width: 1180, height: 820, finger: true, mouse: false, board: false, size: '44 by 44' },
  { what: 'a phone', width: 390, height: 844, finger: true, mouse: false, board: false, size: '' },
])
  test(`${what}, ${width} by ${height}: the signs of the rows are of one size and stand apart`, async () => {
    const context = await (mouse ? both : site.browser).newContext({ viewport: { width, height }, hasTouch: finger, reducedMotion: 'reduce' })
    const page = await context.newPage()
    try {
      page.setDefaultTimeout(10_000)
      await page.route('**/api/tasks', async (route) => {
        const answer = await (await route.fetch()).json()
        await route.fulfill({ json: { ...answer, items: [...answer.items, ...items] } })
      })
      for (const view of views) {
        await page.goto('about:blank')
        await page.goto(`${site.url}${board ? '?app=1' : ''}#/${view}${board ? (view.includes('?') ? '&' : '?') + 'board=board' : ''}`)
        await page.locator(view.includes('way=') ? '.panel .hold > .row' : '.hold > .row').first().waitFor()
        assert.deepEqual(await page.evaluate(() => ['(pointer: coarse)', '(any-pointer: coarse)'].map((ask) => matchMedia(ask).matches)), [finger, true])
        const { wrong, sizes, pins, copies } = await look(page)
        assert.deepEqual(wrong, [], view)
        assert.deepEqual(sizes, size ? [size] : [], view)
        if (size) assert.ok(copies && (pins || view === 'history'), `${view}: ${pins} pins, ${copies} signs`)
      }
    } finally {
      await page.unrouteAll({ behavior: 'wait' })
      await context.close()
    }
  })

test('a mouse alone sees both signs at the row it is on, small and beside each other', async () => {
  const page = await site.browser.newPage({ viewport: { width: 1900, height: 1000 }, reducedMotion: 'reduce' })
  try {
    await page.goto(`${site.url}#/tasks`)
    await page.locator('.hold').first().hover()
    const boxes = await page.locator('.hold > :is(.copy, .pin)').evaluateAll((all) => all.map((one) => one.getBoundingClientRect()).map(({ left, width, height }) => ({ left, width, height })))
    assert.deepEqual(boxes.map(({ width, height }) => [width, height]), [[30, 26], [30, 26]])
    assert.equal(boxes[0].left - boxes[1].left, 31)
  } finally {
    await page.close()
  }
})
