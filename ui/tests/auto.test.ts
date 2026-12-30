// Auto in Arrange: the cards of a board fill the chosen screen by themselves, in one movement, and one goes on by hand.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Frame, Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

const edge = { name: 'Corsair Xeneon Edge', width: 2560, height: 720 }
const sources = ['waiting', 'crew', 'queue', 'day', 'load', 'list:claimed', 'chart:cpu', 'list:tasks?project=all&q=ticket']
/** Eight cards as nobody wants them: narrow, one beside the other, and room left over. */
const crowd = sources.map((source, x) => ({ source, x, y: 0, w: 1, h: 7 }))
let made = 0
async function arranging(board: object, viewport = { width: 1600, height: 900 }, more: { hasTouch?: boolean; reducedMotion?: 'reduce' } = {}) {
  const context = await site.browser.newContext({ viewport, ...more })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  const wrong: string[] = []
  page.on('pageerror', (e) => wrong.push(e.message))
  const id = `ca${(made++).toString(16)}`
  const saved = await page.request.post(`${site.url}api/boards/change`, { data: { board: { id, name: `Auto ${id}`, ...board } } })
  assert.ok(saved.ok(), await saved.text())
  await page.goto(`${site.url}#/board/${id}`)
  await page.locator('.tile').first().waitFor()
  await page.getByRole('button', { name: 'Arrange', exact: true }).click()
  await page.getByRole('button', { name: 'Auto', exact: true }).waitFor()
  return { page, context, wrong, id }
}
const inside = async (page: Page) => (await page.locator('iframe.shown').waitFor(), (await (await page.locator('iframe').elementHandle())!.contentFrame())!)
const rest = (page: Page | Frame) => page.waitForFunction(() => document.getAnimations().every((one) => one.playState !== 'running'))
const tiles = async (page: Page | Frame) => (await rest(page), page.evaluate(() => {
  const own = document.querySelector('.cards')!.getBoundingClientRect()
  return Object.fromEntries([...document.querySelectorAll<HTMLElement>('.tile')].map((tile) => {
    const { x, y, width, height } = tile.querySelector('.sheet')!.getBoundingClientRect()
    return [tile.dataset.glide!, [x - own.x, y - own.y, width, height].map(Math.round)]
  }))
}))
/** The gaps between them are 12 wide; with these the cards take the whole board. */
async function full(page: Page | Frame) {
  const all = Object.values(await tiles(page))
  const { width, height } = await page.evaluate(() => document.querySelector('.cards')!.getBoundingClientRect())
  const taken = all.reduce((sum, [, , w, h]) => sum + (w + 12) * (h + 12), 0)
  assert.ok(Math.abs(taken / ((width + 12) * (height + 12)) - 1) < 0.01, `${taken} of ${(width + 12) * (height + 12)}`)
  for (const [, , w, h] of all) assert.ok(w >= 249 && h >= 159, `${w} by ${h} can be read`)
}

for (const way of ['mouse', 'finger', 'key'] as const)
  test(`by ${way}: eight cards fill the Xeneon Edge, Cancel brings back what was, and Done keeps it`, async () => {
    const { page, context, wrong, id } = await arranging({ cards: crowd, screen: edge }, undefined, { hasTouch: way === 'finger', reducedMotion: 'reduce' })
    try {
      const press = async (name: string) => {
        const button = page.getByRole('button', { name, exact: true })
        if (way === 'mouse') await button.click()
        else if (way === 'finger') await button.tap()
        else await button.focus().then(() => page.keyboard.press('Enter'))
      }
      let frame = await inside(page)
      await frame.locator('.tile').nth(7).waitFor()
      const start = await tiles(frame)
      await press('Auto')
      await full(frame)
      const laid = await tiles(frame)
      assert.deepEqual(Object.keys(laid), sources, 'none is added or taken off')
      const hint = () => page.getByRole('button', { name: 'Auto', exact: true }).getAttribute('data-tip')
      assert.equal(await hint(), 'Gives all cards the same size')
      await press('Auto')
      await full(frame)
      const even = Object.values(await tiles(frame)).map(([, , w, h]) => (w + 12) * (h + 12))
      assert.ok(Math.max(...even) / Math.min(...even) < 1.02, `eight cards alike: ${even}`)
      assert.equal(await hint(), 'Gives each card the size its content needs')
      await press('Auto')
      assert.deepEqual(await tiles(frame), laid, 'back to the layout by content')
      await press('Cancel')
      await press('Arrange')
      frame = await inside(page)
      await frame.locator('.tile').nth(7).waitFor()
      assert.deepEqual(await tiles(frame), start)
      await press('Auto')
      // One goes on by hand from there.
      await frame.locator('.waiting .move').focus()
      await page.keyboard.press('ArrowDown')
      const moved = await tiles(frame)
      assert.notDeepEqual(moved, laid)
      await page.keyboard.press('Escape')
      assert.deepEqual(await tiles(frame), laid)
      await press('Done')
      await page.getByRole('button', { name: 'Arrange', exact: true }).waitFor()
      await page.setViewportSize({ width: edge.width, height: edge.height })
      // In a window of its own on that screen every card has the size it had in Arrange.
      await page.goto(`${site.url}?app=1#/board/${id}`)
      await page.locator('.tile').nth(7).waitFor()
      assert.deepEqual(await tiles(page), laid)
      assert.deepEqual(wrong, [])
    } finally {
      await context.close()
    }
  })

for (const [presses, says] of [[1, 'by content'], [2, 'all alike']] as const) test(`all go to their places in one movement, each straight: ${says}`, async () => {
  const { page, context } = await arranging({ cards: crowd }, { width: 2560, height: 720 })
  try {
    const auto = page.getByRole('button', { name: 'Auto', exact: true })
    if (presses === 2) await auto.click()
    await rest(page)
    // Press and pause in the same turn. Even if the browser misses every picture, the movement itself is there.
    const frames = await auto.evaluate((button: HTMLElement) => {
      const sheets = [...document.querySelectorAll<HTMLElement>('.tile > .sheet')]
      const look = () => Object.fromEntries(sheets.map((sheet) => {
        const { x, y, width, height } = sheet.getBoundingClientRect()
        return [sheet.parentElement!.dataset.glide!, [x, y, width, height]]
      }))
      const frames = [look()]
      button.click()
      const moves = sheets.flatMap((sheet) => sheet.getAnimations())
      for (const move of moves) move.pause()
      for (const part of [0, 1 / 8, 1 / 4, 1 / 2, 3 / 4]) {
        for (const move of moves) move.currentTime = part * Number(move.effect!.getComputedTiming().endTime)
        frames.push(look())
      }
      for (const move of moves) move.finish()
      frames.push(look())
      return frames
    })
    await full(page)
    for (const name of sources) {
      const distance = (from: number[], to: number[]) => Math.hypot(...from.map((value, n) => value - to[n]))
      const left = frames.map((frame) => distance(frame[name], frames.at(-1)![name]))
      assert.ok(distance(frames[0][name], frames[1][name]) < 0.6, `${name} starts where it stood`)
      assert.ok(left.some((far) => far > 1 && far < left[0] - 1), `${name} does not jump`)
      left.forEach((far, n) => {
        assert.ok(!n || far <= left[n - 1] + 0.6, `${name} turns round`)
        assert.ok(distance(frames[0][name], frames[n][name]) + far <= left[0] + 0.6, `${name} goes straight`)
      })
    }
  } finally {
    await context.close()
  }
})

test('where so many cannot be read it is said and nothing moves, until a larger size is chosen', async () => {
  const { page, context } = await arranging({ cards: crowd, screen: { name: 'Xeneon Edge widget, Small', width: 840, height: 344 } }, undefined, { reducedMotion: 'reduce' })
  try {
    let frame = await inside(page)
    await frame.locator('.tile').nth(7).waitFor()
    const start = await tiles(frame)
    await page.getByRole('button', { name: 'Auto', exact: true }).click()
    await page.getByRole('alert').getByText('These 8 cards cannot all be read on Xeneon Edge widget, Small.').waitFor()
    assert.deepEqual(await tiles(frame), start)
    await page.getByRole('button', { name: /^Lay out for/ }).click()
    await page.locator('#size .row').filter({ hasText: 'Widget, Large' }).click()
    await page.getByRole('alert').waitFor({ state: 'detached' })
    await frame.waitForFunction(() => innerWidth === 1688).catch(() => {})
    frame = await inside(page)
    await frame.locator('.tile').nth(7).waitFor()
    await page.getByRole('button', { name: 'Auto', exact: true }).click()
    await full(frame)
  } finally {
    await context.close()
  }
})

test('on a phone a card more than the ready ones is let in, and a card on a board is as high as the board has it', async () => {
  const { page, context } = await arranging({ shelf: ['chart:cpu'], screen: { name: 'Phone', width: 390, height: 844 } }, undefined, { reducedMotion: 'reduce' })
  try {
    const frame = await inside(page)
    await frame.locator('.tile').nth(5).waitFor()
    await page.getByRole('button', { name: 'Add card', exact: true }).click()
    await page.locator('#tray .row').filter({ hasText: 'CPU' }).click()
    await frame.locator('.tile').nth(6).waitFor()
    await full(frame)
    assert.equal(await page.getByRole('alert').count(), 0)
    for (const [card, tile] of await frame.evaluate(() => [...document.querySelectorAll('.tile')].map((one) => [one.querySelector('.stand')!.getBoundingClientRect().height, one.getBoundingClientRect().height])))
      assert.equal(Math.round(card), Math.round(tile))
  } finally {
    await context.close()
  }
})
