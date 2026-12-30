// A board in a window of its own, as `praetorium board` opens it, on a screen that is touched: the cards alone, the bar that
// is drawn from the upper edge, and what a tap opens, with the way back.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Page } from 'playwright-core'
import { praetorium, scroll, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

const board = { id: 'd3', name: 'Lookout', cards: [
  { source: 'waiting', x: 0, y: 0, w: 3, h: 7 }, { source: 'chart:speed', x: 0, y: 7, w: 3, h: 5 }, { source: 'crew', x: 3, y: 0, w: 3, h: 6 },
  { source: 'list:work', x: 3, y: 6, w: 3, h: 6 }, { source: 'queue', x: 6, y: 0, w: 3, h: 5 }, { source: 'list:next', x: 6, y: 5, w: 3, h: 7 },
  { source: 'list:tasks?hide=completed', x: 9, y: 0, w: 3, h: 6 }, { source: 'load', x: 9, y: 6, w: 3, h: 6 },
] }
async function open(address: string, use: (page: Page) => Promise<void>, size = { width: 2560, height: 720 }) {
  const context = await site.browser.newContext({ hasTouch: true, reducedMotion: 'reduce', viewport: size })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  const wrong: string[] = []
  page.on('pageerror', (e) => wrong.push(e.message))
  try {
    await page.request.post(`${site.url}api/boards/change`, { data: { board } })
    await page.goto(site.url + address)
    await page.locator('.queue .row').first().waitFor()
    await page.waitForTimeout(400)
    await use(page)
    assert.equal(context.pages().length, 1, 'nothing opens in another window')
    assert.deepEqual(wrong, [])
  } finally {
    // The other device can still be reading a response that belongs to this context.
    await page.unrouteAll({ behavior: 'wait' })
    await context.close()
  }
}
const own = '?app=1#/board/d3'
const tiles = (page: Page) => page.locator('.tile').evaluateAll((all) => all.map((one) => { const { x, y, width, height } = one.getBoundingClientRect(); return [x, y, width, height].map(Math.round) }))
/** What of praetorium is in sight beside the cards. */
const others = (page: Page) => page.locator('a, button, h1, nav, header').evaluateAll((all) => all.filter((one) => !one.closest('.tile') && one.checkVisibility() && one.getBoundingClientRect().bottom > 0).map((one) => one.textContent || one.getAttribute('aria-label')))
async function stroke(page: Page, how: string, [x, y]: [number, number], [dx, dy]: [number, number], half?: () => Promise<void>) {
  const at = (n: number) => ({ x: x + (n * dx) / 8, y: y + (n * dy) / 8 })
  if (how === 'mouse') {
    await page.mouse.move(x, y)
    await page.mouse.down()
    for (let n = 1; n <= 8; n++) {
      await page.mouse.move(at(n).x, at(n).y)
      if (n === 4) await half?.()
    }
    return page.mouse.up()
  }
  const session = await page.context().newCDPSession(page)
  await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [at(0)] })
  for (let n = 1; n <= 8; n++) {
    await page.waitForTimeout(20)
    await session.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [at(n)] })
    if (n === 4) await half?.()
  }
  await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  await session.detach()
}
const bar = (page: Page) => page.locator('.drawer').evaluate((one) => Math.round(one.getBoundingClientRect().bottom))

for (const how of ['touch', 'mouse'])
  for (const [width, height] of [[2560, 720], [720, 2560], [1920, 1080], [390, 844]])
    test(`text brightness by ${how} at ${width} by ${height} changes all three tones during the stroke`, () => open(own, async (page) => {
      await page.emulateMedia({ colorScheme: 'dark' })
      await page.locator('html[data-theme=dark]').waitFor()
      const tones = () => page.locator('.crew .entry .name').first().evaluate((name) => {
        const style = getComputedStyle(name)
        return [style.color, style.getPropertyValue('--ink-2').trim(), style.getPropertyValue('--ink-3').trim()]
      })
      const bright = await tones()
      assert.deepEqual(bright, ['rgb(241, 239, 236)', '#b4b2af', '#8d8b89'])
      await stroke(page, how, [width / 2, 5], [0, 160])
      await page.locator('[popovertarget=light]')[how === 'touch' ? 'tap' : 'click']()
      const slider = page.getByRole('slider', { name: 'Text brightness' })
      assert.ok(await slider.isVisible())
      const box = (await slider.boundingBox())!
      assert.ok(box.height >= 44 && box.x >= 0 && box.x + box.width <= width && box.y + box.height <= height)
      const y = box.y + box.height / 2
      await stroke(page, how, [box.x + box.width - 6, y], [12 - box.width, 0], async () => {
        const middle = await slider.evaluate((el: HTMLInputElement) => {
          const sample = document.createElement('span')
          sample.style.color = `color-mix(in oklab, #f1efec ${el.value}%, #b4b2af)`
          el.after(sample)
          const colour = getComputedStyle(sample).color
          sample.remove()
          return colour
        })
        assert.ok(Math.abs(Number(await slider.inputValue()) - 50) <= 1)
        const now = await tones()
        assert.equal(now[0], middle)
        assert.ok(now.every((tone, i) => tone !== bright[i]))
      })
      const dim = await tones()
      assert.equal(dim[0], 'rgb(180, 178, 175)')
      assert.ok(dim.every((tone, i) => tone !== bright[i]))
      await stroke(page, how, [box.x + 6, y], [box.width - 12, 0])
      assert.deepEqual(await tones(), bright)
    }, { width, height }))

for (const how of ['touch', 'mouse'])
  test(`the bar is drawn from the upper edge by ${how}, over cards that stand still`, () => open(own, async (page) => {
    const still = await tiles(page)
    assert.deepEqual([Math.min(...still.map(([x]) => x)), Math.min(...still.map(([, y]) => y)), Math.max(...still.map(([x, , w]) => x + w)), Math.max(...still.map(([, y, , h]) => y + h))], [12, 12, 2548, 708])
    assert.deepEqual(await others(page), [])
    for (const [x, y] of [[4, 4], [1280, 2], [2556, 716], [640, 360]]) {
      await page.mouse.move(x, y)
      assert.deepEqual(await others(page), [], `the mouse at ${x}, ${y}`)
    }
    const whole = await page.locator('.drawer').evaluate((one) => (one as HTMLElement).offsetHeight)
    // Above the first row of a card, and above the name of one.
    for (const x of [700, 60]) {
      await stroke(page, how, [x, 6], [0, 160], async () => assert.ok((await bar(page)) > 0, 'it follows'))
      assert.equal(await bar(page), whole)
      for (const name of ['Arrange', 'Boards']) assert.ok(await page.getByRole('button', { name, exact: true }).isVisible())
      assert.ok(await page.getByRole('heading', { name: 'Lookout', exact: true }).isVisible())
      assert.deepEqual(await tiles(page), still)
      if (x === 700) await stroke(page, how, [x, 40], [0, -60])
      else if (how === 'touch') await page.touchscreen.tap(1000, 300)
      else await page.mouse.click(1000, 300)
      assert.equal(await bar(page), 0)
      assert.deepEqual(await others(page), [])
      assert.equal(await page.locator('.panel').count(), 0, 'the tap beside it opens nothing')
      assert.deepEqual(await tiles(page), still)
    }
    // Too short, sideways, and from further down. A stroke to the right is the browser's own way back.
    for (const [from, by] of [[[700, 6], [0, 12]], [[700, 6], [-200, 20]], [[700, 200], [0, 200]]] as [[number, number], [number, number]][]) {
      await stroke(page, how, from, by)
      assert.equal(await bar(page), 0, `${from} by ${by}`)
    }
  }))

test('scrolling a card and tapping its first row bring no bar', () => open(own, async (page) => {
  const list = page.locator('.tile .stand', { has: page.getByRole('heading', { name: 'Tasks', exact: true }) }).first()
  const content = list.locator('.content')
  await scroll(page, content, () => content.evaluate((one) => (one.scrollTop = 60)))
  const box = (await content.boundingBox())!
  const before = await content.evaluate((one) => one.scrollTop)
  assert.ok(before > 0, 'it can be scrolled')
  await scroll(page, content, () => stroke(page, 'touch', [box.x + 100, box.y + 10], [0, 150]))
  assert.ok((await content.evaluate((one) => one.scrollTop)) < before)
  assert.equal(await bar(page), 0)
  await page.locator('.crew .entry').first().tap()
  await page.locator('.panel').waitFor()
  assert.equal(await bar(page), 0)
}))

test('Arrange and Boards work from the bar, and the bar stays while one arranges', () => open(own, async (page) => {
  await stroke(page, 'touch', [700, 6], [0, 160])
  await page.getByRole('button', { name: 'Boards', exact: true }).tap()
  const dialog = page.getByRole('dialog', { name: 'Boards' })
  await dialog.getByRole('button', { name: 'New board' }).waitFor()
  assert.equal(await dialog.getByText('main window').count(), 0)
  await dialog.getByRole('button', { name: 'Close boards' }).tap()
  await page.getByRole('button', { name: 'Arrange', exact: true }).tap()
  await page.getByRole('button', { name: 'Done', exact: true }).waitFor()
  assert.equal(await page.locator('.drawer').count(), 0)
  await page.getByRole('button', { name: 'Cancel', exact: true }).tap()
  await page.locator('.drawer').waitFor({ state: 'attached' })
  assert.deepEqual(await others(page), [])
}))

for (const [where, address] of [['its own window', own], ['a widget', '#/widget/d3']])
  test(`in ${where} a tap opens on the board, and each pill has a way back`, () => open(address, async (page) => {
    const still = await tiles(page)
    const at = page.url()
    for (const row of ['.crew .entry', '.queue .row']) {
      await page.locator(row).first().tap()
      await page.locator('.panel .inner').waitFor()
      assert.deepEqual(await tiles(page), still)
      const close = page.getByRole('button', { name: 'One step out' })
      const { width, height } = (await close.boundingBox())!
      assert.ok(width >= 44 && height >= 44, `${width} by ${height}`)
      await close.tap()
      await page.locator('.panel').waitFor({ state: 'detached' })
      assert.equal(page.url(), at)
    }
    // One list is folded, and is so when one comes back.
    await page.locator('.queue .switch').nth(1).tap()
    await page.waitForURL(/hide=claimed/)
    const left = page.url()
    const pills = page.locator('.tile a.pill')
    const n = await pills.count()
    assert.ok(n >= 5, `${n} pills`)
    for (let i = 0; i < n; i++) {
      const name = await pills.nth(i).textContent()
      await pills.nth(i).tap()
      const back = page.getByRole('link', { name: 'Go back', exact: true })
      await back.waitFor()
      assert.equal(await page.locator('.tile').count(), 0, `${name} has the whole board`)
      assert.equal(await page.locator('nav[aria-label=Views], .command, .loom').count(), 0, 'and no menu')
      const { width, height, y } = (await back.boundingBox())!
      assert.ok(width >= 44 && height >= 44 && y >= 0, name!)
      if (name === 'Tasks' && await page.locator('.column').count()) {
        // Also with a thing open there, and after the page was loaded anew.
        await page.locator('.column .task').first().tap()
        await page.locator('.panel').waitFor()
        await page.reload()
      }
      await back.tap()
      await page.locator('.queue .row').first().waitFor()
      assert.equal(page.url(), left)
      assert.equal(await page.locator('.queue .switch').nth(1).getAttribute('aria-expanded'), 'false')
      assert.deepEqual(await tiles(page), still)
    }
  }))

test('the bar closes the window where Praetorium has one of its own, and only there', () => open(own, async (page) => {
  const close = page.getByRole('button', { name: 'Close', exact: true })
  assert.equal(await close.count(), 0)
  // What that window gives its page before anything of it runs.
  await page.addInitScript(() => Object.assign(window, { praetoriumClose: () => (document.title = 'closed') }))
  await page.reload()
  await page.locator('.queue .row').first().waitFor()
  assert.deepEqual(await others(page), [])
  await stroke(page, 'touch', [700, 6], [0, 160])
  assert.ok((await close.boundingBox())!.height >= 44)
  await close.tap()
  assert.equal(await page.title(), 'closed')
}))

test('the bar centres equal filter-sized buttons and leaves Close alone at the right', () => open(own, async (page) => {
  await page.goto(site.url + '#/code')
  const filter = await page.getByRole('button', { name: 'Any case' }).evaluate((el) => {
    const { fontSize, padding } = getComputedStyle(el)
    return { height: el.getBoundingClientRect().height, fontSize, padding }
  })
  await page.addInitScript(() => Object.assign(window, { praetoriumClose() {} }))
  await page.goto(site.url + own)
  await page.locator('.queue .row').first().waitFor()
  await page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
  const drawer = page.locator('.drawer')
  const close = drawer.getByRole('button', { name: 'Close', exact: true })
  await close.waitFor()
  await page.evaluate(() => document.fonts.ready)
  for (const [width, height] of [[2560, 720], [3840, 2160], [390, 844]]) {
    await page.setViewportSize({ width, height })
    for (const several of [false, true]) {
      await page.evaluate((several) => dispatchEvent(new CustomEvent('praetoriumscreens', { detail: several ? [{ key: 'a' }, { key: 'b' }] : [] })), several)
      const buttons = drawer.getByRole('button')
      const all = await buttons.evaluateAll((els) => els.map((el) => {
        const { left, right, top, bottom, width, height } = el.getBoundingClientRect()
        const { fontSize, padding } = getComputedStyle(el)
        return { name: el.getAttribute('aria-label') || el.textContent.trim(), left, right, top, bottom, width, height, fontSize, padding, icon: el.querySelector('svg')?.clientWidth }
      }))
      const x = all.pop()!
      assert.equal(x.name, 'Close')
      assert.deepEqual(all.map(b => b.name), ['Arrange', 'Boards', 'Light or dark: System', ...(several ? ['Move to another screen'] : [])])
      for (const b of all) {
        assert.deepEqual({ height: b.height, fontSize: b.fontSize, padding: b.padding }, filter, b.name)
        assert.ok(Math.abs(b.width - all[0].width) < 1, JSON.stringify(all))
        if (b.icon) assert.equal(b.icon, all[1].icon, b.name)
      }
      const last = all.at(-1)!
      assert.ok(Math.abs(all[0].left + last.right - width) < 1, 'centred on the window')
      assert.ok(x.left > last.left && (x.left - last.right >= x.width || last.top > x.bottom), 'Close stands apart')
      assert.equal(width - x.right, await drawer.evaluate(el => parseFloat(getComputedStyle(el).paddingRight)))
      assert.equal(x.width, x.height)
      assert.equal(x.height, filter.height)
      assert.ok(x.icon)
      assert.equal(await close.getAttribute('data-tip'), 'Close')
    }
  }
}))

test('each menu of the board bar opens under its button and fits on the screen', () => open(own, async (page) => {
  await page.addInitScript(() => Object.assign(window, {
    praetoriumScreens: () => dispatchEvent(new CustomEvent('praetoriumscreens', { detail: [
      { key: 'a', name: 'Edge', width: 2560, height: 720, here: true }, { key: 'b', name: 'Desk', width: 1920, height: 1080 },
    ] })),
  }))
  const withPages = { ...board, id: 'd4', name: 'Pier', pages: ['plugin:pier/water'] }
  const answer = await page.request.post(`${site.url}api/boards/change`, { data: { board: withPages } })
  assert.ok(answer.ok(), await answer.text())
  await page.goto(site.url + '?app=1&private=1#/board/d4')
  await page.locator('.queue .row').first().waitFor()
  await page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
  async function check(id: string, how: 'tap' | 'click' | 'key') {
    const button = page.locator(`[popovertarget="${id}"]`)
    const menu = page.locator('#' + id)
    if (how === 'key') await button.press('Enter')
    else await button[how]()
    await menu.waitFor()
    const { width, height } = page.viewportSize()!
    const b = (await button.boundingBox())!, m = (await menu.boundingBox())!
    const x = b.x + b.width / 2, gap = m.y - (b.y + b.height)
    const where = JSON.stringify({ id, how, width, height, b, m })
    assert.ok(m.x >= 0 && m.x + m.width <= width && m.y + m.height <= height, where)
    assert.ok(gap >= 0 && gap <= b.height / 2 && m.x <= x && x <= m.x + m.width, where)
    if (Math.min(x, width - x) >= m.width / 2 + gap) assert.ok(Math.abs(m.x + m.width / 2 - x) < 1, where)
    await page.keyboard.press('Escape')
    await menu.waitFor({ state: 'hidden' })
  }
  await check('light', 'tap')
  await check('screens', 'key')
  await page.setViewportSize({ width: 390, height: 844 })
  await check('screens', 'tap')
  await page.getByRole('button', { name: 'Arrange', exact: true }).tap()
  await check('tray', 'click')
  await check('pages', 'key')
  await page.setViewportSize({ width: 844, height: 390 })
  await check('size', 'tap')
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto(site.url + '#/board/d3')
  await check('light', 'click')
  await page.locator('[popovertarget="light"]').press('Enter')
  const light = page.locator('#light')
  const first = await light.boundingBox()
  await page.goBack()
  await light.waitFor({ state: 'hidden' })
  await page.goForward()
  await light.waitFor()
  assert.deepEqual(await light.boundingBox(), first)
}))

test('the mouse takes the window along by an empty place of the bar, and a finger or a button does not', () => open(own, async (page) => {
  const bring = () => page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
  // Nothing takes it along in a browser: there the stroke puts the bar away.
  await bring()
  await page.waitForTimeout(100)
  const at: [number, number] = [640, 26] // Empty space between the title and the controls.
  await stroke(page, 'mouse', at, [0, -40])
  await page.waitForTimeout(100)
  assert.equal(await bar(page), 0)
  await page.addInitScript(() => Object.assign(window, { praetoriumMove: () => (document.title += '+') }))
  await page.reload()
  await page.locator('.queue .row').first().waitFor()
  const title = await page.title()
  await bring()
  await page.waitForTimeout(100)
  await stroke(page, 'mouse', at, [4, 2])
  assert.equal(await page.title(), title, 'it was only a click')
  for (const by of [[60, 0], [0, 60], [0, -40]] as [number, number][]) await stroke(page, 'mouse', at, by)
  assert.equal(await page.title(), `${title}+++`, 'once for each stroke')
  assert.ok((await bar(page)) > 0, 'the bar stays')
  const arrange = (await page.getByRole('button', { name: 'Arrange', exact: true }).boundingBox())!
  await stroke(page, 'mouse', [arrange.x + 10, arrange.y + 10], [arrange.width, 0])
  await stroke(page, 'touch', at, [0, -40])
  await page.waitForTimeout(100)
  assert.equal(await page.title(), `${title}+++`)
  assert.equal(await bar(page), 0, 'a finger puts it away')
}))

test('a finger held still takes the window by the bar and its edges beside it, and nothing else does', () => open(own, async (page) => {
  type Told = Window & { held: string[] }
  await page.addInitScript(() => Object.assign(window, { held: [], praetoriumHold: (edges: string) => (window as unknown as Told).held.push(edges) }))
  await page.reload()
  await page.locator('.queue .row').first().waitFor()
  const session = await page.context().newCDPSession(page)
  const touch = (type: string, x = 0, y = 0) => session.send('Input.dispatchTouchEvent', { type: type as 'touchStart', touchPoints: type === 'touchEnd' ? [] : [{ x, y }] })
  const held = () => page.evaluate(() => (window as unknown as Told).held.splice(0))
  const over = () => page.evaluate(() => dispatchEvent(new CustomEvent('praetoriumlet', { detail: [] })))
  const hold = async (x: number, y: number) => {
    await touch('touchStart', x, y)
    await page.waitForTimeout(700)
    const [told, shows] = [await held(), await page.locator('.frame').count()]
    await touch('touchEnd')
    await over()
    assert.equal(shows, told.length, 'it shows what is held')
    assert.equal(await page.locator('.frame').count(), 0)
    return told
  }
  // Without the bar a held finger is one of the page.
  assert.deepEqual(await hold(1280, 600), [])
  await page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
  await page.waitForTimeout(200)
  assert.deepEqual(await hold(640, 26), [''])
  for (const [x, y, edges] of [[60, 360, 'left'], [2500, 360, 'right'], [1280, 700, 'bottom'], [1280, 120, 'top'], [2500, 700, 'right bottom'], [60, 120, 'left top']] as const)
    assert.deepEqual(await hold(x, y), [edges])
  assert.ok((await bar(page)) > 0, 'the bar stays')
  const arrange = (await page.getByRole('button', { name: 'Arrange', exact: true }).boundingBox())!
  assert.deepEqual(await hold(arrange.x + 10, arrange.y + 10), [], 'a button is no empty place')
  // The held button may have been pressed; from here on anew.
  await page.reload()
  await page.locator('.queue .row').first().waitFor()
  await page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
  await page.waitForTimeout(200)
  assert.deepEqual(await hold(1280, 360), [], 'the middle has no edge')
  await page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
  await page.waitForTimeout(200)
  // Windows keeps a finger near the edge of the screen. The window tells of it, and it holds and swipes as well.
  const kept = (kind: string, x: number, y: number) => page.evaluate((detail) => dispatchEvent(new CustomEvent('praetoriumkept', { detail })), [kind, x, y])
  await kept('down', 640, 20)
  await page.waitForTimeout(700)
  assert.deepEqual(await held(), [''])
  await over()
  await kept('down', 640, 300)
  await page.waitForTimeout(700)
  assert.deepEqual(await held(), [], 'only on the bar')
  await kept('down', 640, 30)
  for (const y of [22, 14, 4]) await kept('move', 640, y)
  await kept('up', 640, 4)
  await page.waitForTimeout(200)
  assert.equal(await bar(page), 0, 'a swipe up puts it away')
  await page.waitForTimeout(500)
  assert.deepEqual(await held(), [], 'a swipe holds nothing')
}))

test('the bar sends the window to another screen where there are several', () => open(own, async (page) => {
  type Told = Window & { screens: object[]; sent: string[] }
  const screen = (key: string, name: string, width: number, height: number, here = false) => ({ key, name, width, height, here })
  const several = [screen('a', 'XENEON EDGE', 2560, 720, true), screen('b', 'Alike', 1920, 1080), screen('c', 'Alike', 1920, 1080)]
  const button = page.getByRole('button', { name: 'Move to another screen' })
  const bring = async () => {
    await page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
    await page.waitForTimeout(200)
  }
  await bring()
  assert.equal(await button.count(), 0, 'a browser has none')
  await page.addInitScript(() => {
    const told = window as unknown as Told
    told.screens = []
    told.sent = []
    Object.assign(window, {
      praetoriumScreens: () => dispatchEvent(new CustomEvent('praetoriumscreens', { detail: told.screens })),
      praetoriumSend: (key: string) => told.sent.push(key),
    })
  })
  const tell = (screens: object[]) => page.evaluate((all) => {
    dispatchEvent(new CustomEvent('praetoriumscreens', { detail: ((window as unknown as Told).screens = all) }))
  }, screens)
  await page.reload()
  await page.locator('.queue .row').first().waitFor()
  await tell(several.slice(0, 1))
  await bring()
  assert.equal(await button.count(), 0, 'there is no other one')
  await tell(several)
  assert.ok((await button.boundingBox())!.height >= 44)
  await button.tap()
  const rows = page.locator('#screens .row')
  assert.deepEqual((await rows.allTextContents()).map((text) => text.trim()), ['XENEON EDGE, 2560 × 720Here', 'Alike, 1920 × 1080, number 1', 'Alike, 1920 × 1080, number 2'])
  assert.deepEqual(await page.locator('#screens [aria-current=true]').count(), 1)
  assert.ok((await bar(page)) > 0, 'the bar stays while its list is open')
  for (const row of await rows.all()) assert.ok((await row.boundingBox())!.height >= 44)
  await rows.nth(2).tap()
  assert.deepEqual(await page.evaluate(() => (window as unknown as Told).sent), ['c'])
  assert.ok(await rows.first().isHidden())
  assert.ok((await bar(page)) > 0, 'one can send it back')
  await page.goto(page.url().replace('?app=1', '?app=1&private=1'))
  await page.locator('.drawer').waitFor({ state: 'attached' })
  await tell(several)
  await bring()
  await button.tap()
  assert.deepEqual((await rows.allTextContents()).map((text) => text.trim()), ['Screen 1Here', 'Screen 2', 'Screen 3'])
}))

test('in an ordinary window the menu marks Boards and leads straight to Tasks', () => open('#/board/d3', async (page) => {
  const menu = page.getByRole('navigation', { name: 'Views' })
  assert.ok(await menu.isVisible(), 'the board has the Views menu')
  assert.equal(await menu.getByRole('link', { name: 'Boards' }).getAttribute('aria-current'), 'page')
  await menu.getByRole('link', { name: 'Tasks' }).tap()
  await page.getByRole('main', { name: 'Tasks' }).waitFor()
  assert.equal(await page.getByRole('link', { name: 'Go back' }).count(), 0)
}))

test('in an ordinary window the bar is there, and a pill leads to the page with the menu', () => open('#/board/d3', async (page) => {
  assert.equal(await page.locator('.drawer').count(), 0)
  for (const name of ['Arrange', 'Boards']) assert.ok(await page.getByRole('button', { name, exact: true }).isVisible())
  await page.getByRole('link', { name: /in Tasks$/ }).first().tap()
  await page.getByRole('main', { name: 'Tasks' }).waitFor()
  assert.equal(await page.getByRole('link', { name: 'Go back' }).count(), 0)
}))

test('the window of a board tells where it is', () => open(own, async (page) => {
  const told = page.waitForRequest(/api\/boards\/screen/)
  await page.setViewportSize({ width: 2400, height: 700 })
  assert.equal((await told).postDataJSON().id, 'd3')
}))

test("the window's word brings the bar", () => open(own, async (page) => {
  await page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
  await page.waitForTimeout(100)
  assert.ok((await bar(page)) > 0)
  await page.touchscreen.tap(1000, 400)
  await page.waitForTimeout(100)
  assert.equal(await bar(page), 0)
}))

// The rubber itself shows in no browser without a window, so this holds only what keeps it off.
test('nothing stretches or goes back a page under a finger', () => open(own, async (page) => {
  assert.equal(await page.evaluate(() => getComputedStyle(document.documentElement).overscrollBehavior), 'none')
}))

test('what a tap opens has the space of the cards round it, and a stroke opens nothing', () => open(own, async (page) => {
  const still = await tiles(page)
  const row = page.locator('.crew .entry').first()
  const { x, y } = (await row.boundingBox())!
  for (const by of [[0, 20], [20, 0], [0, 160], [160, 0]] as [number, number][]) {
    await stroke(page, 'touch', [x + 60, y + 20], by)
    await page.waitForTimeout(100)
    assert.equal(await page.locator('.panel').count(), 0, `${by}`)
  }
  await row.tap()
  const panel = page.locator('.panel')
  await panel.waitFor()
  const space = () => panel.evaluate((one) => {
    const { left, top, right, bottom } = one.getBoundingClientRect()
    return [left, top, innerWidth - right, innerHeight - bottom]
  })
  assert.deepEqual((await space()).slice(1), [12, 12, 12])
  assert.deepEqual(await tiles(page), still)
  await page.getByRole('button', { name: 'Over the whole width' }).tap()
  assert.deepEqual(await space(), [12, 12, 12, 12])
}))

for (const how of ['touch', 'mouse', "the window's word"])
  test(`the bar, brought by ${how}, closes the details and stays, and Arrange begins from it`, () => open(own, async (page) => {
    const at = page.url()
    await page.locator('.crew .entry').first().tap()
    await page.locator('.panel').waitFor()
    if (how !== "the window's word") {
      // Not far enough: the details stay, also while it is drawn.
      const height = await page.locator('.drawer').evaluate((one) => (one as HTMLElement).offsetHeight)
      await stroke(page, how, [700, 6], [0, Math.round(height * 0.25)])
      await page.waitForTimeout(100)
      assert.equal(await bar(page), 0)
      assert.equal(await page.locator('.panel:not([inert])').count(), 1)
      await stroke(page, how, [700, 6], [0, 160], async () => assert.equal(await page.locator('.panel:not([inert])').count(), 1, 'it is only being drawn'))
    } else await page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
    await page.locator('.panel').waitFor({ state: 'detached' })
    await page.waitForTimeout(100)
    assert.ok((await bar(page)) > 0, 'the bar stays')
    assert.equal(page.url(), at)
    assert.equal(await page.locator('.tile [aria-current=true]').count(), 0)
    await page.getByRole('button', { name: 'Arrange', exact: true }).tap()
    await page.getByRole('button', { name: 'Done', exact: true }).waitFor()
    // While one arranges there is no such bar, and the stroke does nothing.
    await page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
    await stroke(page, 'mouse', [700, 4], [0, 160])
    assert.ok(await page.getByRole('button', { name: 'Done', exact: true }).isVisible())
    await page.getByRole('button', { name: 'Cancel', exact: true }).tap()
    await page.locator('.drawer').waitFor({ state: 'attached' })
    assert.equal(await page.locator('.panel').count(), 0)
  }))

test('in an ordinary window Arrange stands beside open details, closes them and begins', () => open('#/board/d3', async (page) => {
  await page.locator('.crew .entry').first().click()
  await page.locator('.panel').waitFor()
  await page.getByRole('button', { name: 'Arrange', exact: true }).click()
  await page.getByRole('button', { name: 'Done', exact: true }).waitFor()
  await page.waitForTimeout(200)
  assert.ok(await page.getByRole('button', { name: 'Done', exact: true }).isVisible(), 'and goes on')
  assert.equal(await page.locator('.panel').count(), 0)
  await page.getByRole('button', { name: 'Cancel', exact: true }).click()
  await page.getByRole('button', { name: 'Arrange', exact: true }).waitFor()
  assert.equal(await page.locator('.panel').count(), 0)
}))

test('on another device there is no Arrange, with details open or without', () => open('#/board/d3', async (page) => {
  // The same pages under a name that is not this machine's, as a phone or a tablet has them.
  await page.route('http://harbour.test/**', async (route) => {
    const { pathname, search } = new URL(route.request().url())
    // The news never end, and nothing here asks for them.
    if (pathname === '/api/news') return route.abort()
    const response = await page.request.fetch(site.url.slice(0, -1) + pathname + search)
    await route.fulfill({ response, body: pathname === '/' ? (await response.text()).replace(/ data-local(="[^"]*")?/, '') : await response.body() })
  })
  await page.goto('http://harbour.test/#/board/d3')
  await page.locator('.crew .entry').first().waitFor()
  const arrange = page.getByRole('button', { name: 'Arrange', exact: true })
  assert.equal(await arrange.count(), 0)
  await page.locator('.crew .entry').first().tap()
  await page.locator('.panel').waitFor()
  assert.equal(await arrange.count(), 0)
  assert.ok(await page.getByRole('button', { name: 'Boards', exact: true }).isVisible())
}, { width: 1180, height: 820 }))
