// Round the cards of a board is the same space as between two of them.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Frame, Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

const cards = [['waiting', 0, 0, 3, 5], ['crew', 3, 0, 3, 12], ['queue', 6, 0, 3, 12], ['day', 0, 5, 3, 7], ['load', 9, 0, 3, 12]].map(([source, x, y, w, h]) => ({ source, x, y, w, h }))
const edge = { name: 'Corsair Xeneon Edge', width: 2560, height: 720 }
const boards = {
  e1: { ...edge }, e2: { name: 'Corsair Xeneon Edge', width: 720, height: 2560 }, e3: { name: 'Full HD monitor', width: 1920, height: 1080 },
  e4: { name: 'Tablet', width: 1180, height: 820 }, e5: { name: 'Xeneon Edge widget, Large', width: 1688, height: 696 }, e6: null,
}
/** How far the cards are from the edges of what the board has, and from each other, in points of the window. */
const spaces = async (from: Page | Frame) => {
  await from.locator('.load .reading').first().waitFor()
  await from.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))
  return from.evaluate(() => {
    const all = [...document.querySelectorAll('.tile')].map((one) => one.getBoundingClientRect())
    const [around, waiting, crew, day] = ['.around', '.waiting', '.crew', '.day'].map((one) => document.querySelector(one)!.getBoundingClientRect())
    return {
      left: Math.min(...all.map((box) => box.left)) - around.left, right: around.right - Math.max(...all.map((box) => box.right)),
      above: Math.min(...all.map((box) => box.top)) - around.top, below: around.bottom - Math.max(...all.map((box) => box.bottom)),
      beside: crew.left - waiting.right, between: day.top - waiting.bottom,
    }
  })
}
const near = (a: number, b: number) => Math.abs(a - b) < 0.5

for (const [id, address, width, height, even] of [
  ['e1', '?app=1#/board/', 2560, 720, 'all'], ['e2', '?app=1#/board/', 720, 2560, 'all'], ['e3', '?app=1#/board/', 1920, 1080, 'all'],
  // The browser enlarges, and the picture is the same.
  ['e1', '?app=1#/board/', 1280, 360, 'all'],
  ['e6', '?app=1#/board/', 1920, 1080, 'all'], ['e6', '#/board/', 1920, 1080, 'all'], ['e4', '#/board/', 1180, 820, 'all'],
  // The board keeps its shape, and what the window has more is left in one direction.
  ['e1', '#/board/', 2560, 720, 'one'], ['e3', '#/board/', 1600, 900, 'one'], ['e5', '#/board/', 1600, 900, 'one'],
  ['e5', '#/widget/', 1688, 696, 'none'],
] as const)
  test(`${address}${id} at ${width} by ${height}: the space round the cards is that between them`, async () => {
    const page = await site.browser.newPage({ viewport: { width, height }, reducedMotion: 'reduce' })
    try {
      const saved = await page.request.post(`${site.url}api/boards/change`, { data: { board: { id, name: id, cards, screen: boards[id] } } })
      assert.ok(saved.ok() || (await saved.text()).includes('changed'), await saved.text())
      await page.goto(site.url + address + id)
      const { left, right, above, below, beside, between } = await spaces(page)
      const says = JSON.stringify({ left, right, above, below, beside, between })
      assert.ok(near(beside, between) && near(left, right) && near(above, below), says)
      if (even === 'none') assert.ok([left, above].every((one) => near(one, 0)), says)
      else assert.ok(near(Math.min(left, above), between) && (even === 'one' || near(left, above)), says)
      if (even !== 'one' || id !== 'e1') return
      // Arrange shows it as its own window does, without a bar.
      await page.getByRole('button', { name: 'Arrange', exact: true }).click()
      await page.locator('iframe.shown').waitFor()
      const frame = (await (await page.locator('iframe').elementHandle())!.contentFrame())!
      assert.deepEqual(Object.values(await spaces(frame)).map(Math.round), Array(6).fill(12))
      assert.equal(await frame.locator('.line').count(), 0)
    } finally {
      await page.close()
    }
  })
