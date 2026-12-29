// A board arranged for a screen that is not this window: what lies in the outline is what that screen will show, only
// drawn smaller, and it is dragged as exactly.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Frame, Page } from 'playwright-core'
import { choose, hasBar, isWidget, known, turn, type Screen } from '../src/lib/screens.ts'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

let made = 0
async function arranging(viewport = { width: 1600, height: 900 }, hasTouch = false) {
  const context = await site.browser.newContext({ viewport, hasTouch, reducedMotion: 'reduce' })
  // "29 h 59 min" is not to become "30 h" between two pictures.
  await context.clock.setFixedTime(new Date())
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  const wrong: string[] = []
  page.on('pageerror', (e) => wrong.push(e.message))
  const id = `0a${(made++).toString(16)}`
  const saved = await page.request.post(`${site.url}api/boards/change`, { data: { board: { id, name: `Outline ${id}` } } })
  assert.ok(saved.ok(), await saved.text())
  await page.goto(`${site.url}#/board/${id}`)
  await page.locator('.waiting .question').waitFor()
  await page.getByRole('button', { name: 'Arrange', exact: true }).click()
  return { page, context, id, wrong }
}
async function pick(page: Page, name: string) {
  await page.getByRole('button', { name: /^Lay out for/ }).click()
  await page.locator('#size .row').filter({ hasText: name }).first().click()
}
async function inside(page: Page): Promise<Frame> {
  await page.locator('iframe.shown').waitFor()
  const frame = (await (await page.locator('iframe').elementHandle())!.contentFrame())!
  await frame.locator('.waiting .question').waitFor()
  await frame.locator('.load .reading').first().waitFor()
  return frame
}
/** Every element and every line of text on the board, with its place in points. */
const picture = (from: Page | Frame) => from.evaluate(async () => {
  await document.fonts.ready
  await new Promise((done) => setTimeout(done, 400))
  const all: string[] = []
  const say = (what: string, { x, y, width, height }: DOMRect) => all.push([what, ...[x, y, width, height].map((n) => Math.round(n * 2) / 2)].join(' '))
  const walk = document.createTreeWalker(document.querySelector('.cards')!, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT)
  for (let node = walk.nextNode(); node; node = walk.nextNode()) {
    const element = node instanceof Element ? node : node.parentElement!
    // The curves move on with the time, and the handles are there only to arrange.
    if (element.closest('path, circle, .move, .off, .resize')) continue
    if (node instanceof Element) say(node.localName, node.getBoundingClientRect())
    else {
      const range = document.createRange()
      range.selectNodeContents(node)
      for (const line of range.getClientRects()) say(node.data.replace(/\d+/g, '0'), line)
    }
  }
  return all
})

for (const one of known)
  test(`${one.name}: the outline across and upright is what a window of that size shows`, async () => {
    const { page, context, id, wrong } = await arranging()
    try {
      await pick(page, one.short ?? one.name)
      for (const screen of [choose(one), turn(choose(one))] as Screen[]) {
        if (screen.width !== choose(one).width) await page.getByRole('group', { name: 'How it stands' }).getByRole('button', { pressed: false }).click()
        const frame = await inside(page)
        await frame.waitForFunction((width) => innerWidth === width, screen.width)
        if (hasBar(screen)) {
          const tasks = frame.getByRole('navigation', { name: 'Views' }).getByRole('link', { name: 'Tasks' })
          await tasks.focus()
          assert.equal(await tasks.evaluate((link) => document.activeElement === link), false, 'only the outer menu can take you away')
        }
        const outline = await picture(frame)
        const box = (await page.locator('iframe').boundingBox())!
        assert.ok(box.width <= 1600 && box.height <= 900 && Math.abs(box.width / box.height - screen.width / screen.height) < 0.02)
        await page.getByRole('button', { name: 'Done', exact: true }).click()
        await page.getByRole('button', { name: 'Arrange', exact: true }).waitFor()
        const there = await context.newPage()
        await there.setViewportSize({ width: screen.width, height: screen.height })
        await there.goto(`${site.url}${isWidget(screen) || hasBar(screen) ? '' : '?app=1'}#/${isWidget(screen) ? 'widget' : 'board'}/${id}`)
        await there.locator('.waiting .question').waitFor()
        await there.locator('.load .reading').first().waitFor()
        assert.deepEqual(outline, await picture(there))
        await there.close()
        // The choice is kept with the board.
        await page.reload()
        await page.getByRole('button', { name: 'Arrange', exact: true }).click()
        await page.getByRole('button', { name: `Lay out for ${screen.name}`, exact: true }).getByText(`${screen.width} × ${screen.height}`).waitFor()
      }
      assert.deepEqual(wrong, [])
    } finally {
      await context.close()
    }
  })

/** The same lines and elements, in points of the board itself, however large it is drawn. */
const inItself = (from: Page | Frame) => picture(from).then(async (lines) => {
  const [x, y, k] = await from.evaluate(() => {
    const room = document.querySelector<HTMLElement>('.room')!
    const box = room.getBoundingClientRect()
    return [box.x, box.y, box.width / room.offsetWidth]
  })
  return lines.flatMap((line) => {
    const words = line.split(' ')
    const [left, top, wide, high] = words.splice(-4).map(Number)
    // What is not shown has no place.
    return wide && high ? [{ what: words.join(' '), at: [(left - x) / k, (top - y) / k, wide / k, high / k] }] : []
  })
})

// 2560 by 720 with the browser at 150% and at 80%, and an ordinary window of a large and of a small screen.
for (const hasTouch of [false, true])
  test(`a board laid out for the Xeneon Edge is in every window what Arrange shows, by ${hasTouch ? 'finger' : 'mouse'}`, async () => {
    const { page, context, id, wrong } = await arranging({ width: 1600, height: 900 }, hasTouch)
    try {
      await pick(page, 'Corsair Xeneon Edge')
      const arranged = await inItself(await inside(page))
      await page.getByRole('button', { name: 'Done', exact: true }).click()
      await page.getByRole('button', { name: 'Arrange', exact: true }).waitFor()
      for (const [width, height] of [[1707, 480], [3200, 900], [3840, 2020], [1280, 800]]) for (const view of ['board', 'widget']) {
        const there = await context.newPage()
        await there.setViewportSize({ width, height })
        await there.goto(`${site.url}#/${view}/${id}`)
        await there.locator('.waiting .question').waitFor()
        await there.locator('.load .reading').first().waitFor()
        const seen = await inItself(there)
        const where = `${view} in ${width} by ${height}`
        assert.deepEqual(seen.map(({ what }) => what), arranged.map(({ what }) => what), where)
        for (const [n, { what, at }] of seen.entries())
          at.forEach((value, m) => assert.ok(Math.abs(value - arranged[n].at[m]) <= 2, `${where}: ${what} at ${at}, and in Arrange ${arranged[n].at}`))
        // Whole, and as large as there is room.
        const [room, around] = await there.locator('.room').evaluate((room) => [room, room.parentElement!].map((one) => one.getBoundingClientRect()).map(({ x, y, right, bottom, width, height }) => ({ x, y, right, bottom, width, height })))
        assert.ok(room.x >= around.x - 1 && room.y >= around.y - 1 && room.right <= around.right + 1 && room.bottom <= around.bottom + 1, where)
        const space = 2 * 12 * room.width / 2536
        assert.ok(Math.abs(room.width + space - around.width) < 1 || Math.abs(room.height + space - around.height) < 1, where)
        if (!hasTouch) {
          // A curve is read where the pointer is.
          const curve = (await there.locator('.hour svg[role=img]').first().boundingBox())!
          const x = curve.x + curve.width / 2
          await there.mouse.move(x, curve.y + curve.height / 2)
          const mark = (await there.locator('.hour svg[role=img]').first().locator('circle').last().boundingBox())!
          assert.ok(Math.abs(mark.x + mark.width / 2 - x) < curve.width / 60, `${where}: the point is at ${mark.x}, the pointer at ${x}`)
        }
        await there.close()
      }
      assert.deepEqual(wrong, [])
    } finally {
      await context.close()
    }
  })

const drawn = (page: Page) => page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))
for (const [scale, sizes] of [[125, [[2048, 576], [576, 2048]]], [150, [[1707, 480], [480, 1707]]]] as const)
  test(`with ${scale}% set in the system, the outline of the Xeneon Edge is what a window there shows`, async () => {
    const { page, context, id, wrong } = await arranging()
    try {
      await pick(page, 'Corsair Xeneon Edge')
      await page.getByRole('button', { name: /^Lay out for/ }).click()
      await page.getByRole('button', { name: `${scale}%`, exact: true }).click()
      await page.keyboard.press('Escape')
      for (const [n, [width, height]] of sizes.entries()) {
        if (n) await page.getByRole('button', { name: 'Portrait', exact: true }).click()
        const frame = await inside(page)
        await frame.waitForFunction((width) => innerWidth === width, width)
        const outline = await picture(frame)
        await page.getByRole('button', { name: 'Done', exact: true }).click()
        await page.getByRole('button', { name: 'Arrange', exact: true }).waitFor()
        // A window on that screen: so many points, each drawn with more of the screen's own.
        const there = await site.browser.newContext({ viewport: { width, height }, deviceScaleFactor: scale / 100, reducedMotion: 'reduce' })
        await there.clock.setFixedTime(await page.evaluate(() => Date.now()))
        const own = await there.newPage()
        await own.goto(`${site.url}?app=1#/board/${id}`)
        await own.locator('.waiting .question').waitFor()
        await own.locator('.load .reading').first().waitFor()
        // Lines of a pixel are finer there: half a point is no other place.
        const seen = await picture(own)
        assert.equal(seen.length, outline.length)
        for (const [k, line] of seen.entries()) {
          const [a, b] = [line, outline[k]].map((one) => one.split(' '))
          assert.deepEqual(a.slice(0, -4), b.slice(0, -4))
          a.slice(-4).forEach((value, m) => assert.ok(Math.abs(Number(value) - Number(b.slice(-4)[m])) <= 1, `${line} and ${outline[k]}`))
        }
        await there.close()
        await page.reload()
        await page.getByRole('button', { name: 'Arrange', exact: true }).click()
      }
      await page.getByRole('button', { name: /^Lay out for/ }).click()
      assert.equal(await page.getByRole('button', { name: `${scale}%`, exact: true }).getAttribute('aria-pressed'), 'true')
      const said = await page.locator('#size .row .push.quiet').allInnerTexts()
      for (const [n, one] of known.entries()) if (!one.monitor) assert.equal(said[n], one.upright.join(' × '), `${one.name} keeps its size`)
      assert.deepEqual(wrong, [])
    } finally {
      await context.close()
    }
  })

for (const touch of [false, true])
  test(`a size of one's own by ${touch ? 'finger' : 'key'} is kept and turned, and what is no size changes nothing`, async () => {
    const { page, context, wrong } = await arranging({ width: 700, height: 800 }, touch)
    try {
      const use = async (target: ReturnType<Page['locator']>) => touch ? target.tap() : (await target.focus(), page.keyboard.press('Enter'))
      const open = () => use(page.getByRole('button', { name: /^Lay out for/ }))
      const type = async (name: string, text: string) => {
        const field = page.getByLabel(name, { exact: true })
        await use(field)
        if (!touch) await field.press('ControlOrMeta+a')
        await page.keyboard.press('Delete')
        await page.keyboard.type(text)
        await page.keyboard.press('Tab')
      }
      const size = async (width: number, height: number) => (await inside(page)).waitForFunction(([w, h]) => innerWidth === w && innerHeight === h, [width, height])
      await open()
      await type('Own width', '1500')
      await type('Own height', '500')
      await size(1500, 500)
      for (const wrong of ['', '0', 'abc', '-40']) {
        await type('Own width', wrong)
        assert.equal(await page.getByLabel('Own width', { exact: true }).inputValue(), '1500', `after "${wrong}"`)
      }
      await size(1500, 500)
      await page.keyboard.press('Escape')
      await use(page.getByRole('button', { name: 'Portrait', exact: true }))
      await size(500, 1500)
      await use(page.getByRole('button', { name: 'Done', exact: true }))
      await page.getByRole('button', { name: 'Arrange', exact: true }).waitFor()
      await page.reload()
      await use(page.getByRole('button', { name: 'Arrange', exact: true }))
      await size(500, 1500)
      await use(page.getByRole('button', { name: 'Landscape', exact: true }))
      await size(1500, 500)
      const bar = await page.locator('.line').first().evaluate((line) => line.scrollWidth <= line.clientWidth)
      assert.ok(bar, 'the bar holds in a narrow window')
      assert.deepEqual(wrong, [])
    } finally {
      await context.close()
    }
  })

test('a scale can be set where it changes something, and no button looks set that did nothing', async () => {
  const { page, context, wrong } = await arranging()
  try {
    const scales = () => page.locator('#size .more').last().getByRole('button').evaluateAll((all) => all.map((one) => `${one.textContent}${one.getAttribute('aria-pressed') === 'true' ? ' set' : ''}${(one as HTMLButtonElement).disabled ? ' off' : ''}`))
    const open = () => page.getByRole('button', { name: /^Lay out for/ }).click()
    const row = (name: string) => page.locator('#size .row').filter({ hasText: name }).first()
    await open()
    // Before a screen is chosen it is the one that a monitor will be chosen with, and the list says its size.
    await page.getByRole('button', { name: '125%', exact: true }).click()
    assert.deepEqual(await scales(), ['100%', '125% set', '150%'])
    assert.match(await row('Corsair Xeneon Edge').innerText(), /2048 × 576/)
    await page.getByLabel('Own width', { exact: true }).fill('1500')
    await page.keyboard.press('Tab')
    assert.deepEqual(await scales(), ['100% off', '125% off', '150% off'], 'a size of one\'s own is what the browser has')
    await row('Tablet').click()
    await open()
    assert.deepEqual(await scales(), ['100% off', '125% off', '150% off'])
    await row('Corsair Xeneon Edge').click()
    await open()
    assert.deepEqual(await scales(), ['100%', '125% set', '150%'])
    await page.getByRole('button', { name: '150%', exact: true }).click()
    assert.deepEqual(await scales(), ['100%', '125%', '150% set'])
    assert.match(await page.getByRole('button', { name: /^Lay out for/ }).innerText(), /1707 × 480/)
    assert.deepEqual(wrong, [])
  } finally {
    await context.close()
  }
})

const tiles = (frame: Frame) => frame.evaluate(() => Object.fromEntries([...document.querySelectorAll<HTMLElement>('.tile')].map((tile) => {
  const { x, y, width, height } = tile.querySelector('.sheet')!.getBoundingClientRect()
  return [tile.dataset.glide!, [x, y, width, height].map((n) => Math.round(n * 10) / 10)]
})))

for (const touch of [false, true])
  test(`in the outline a card and its corner stay under the ${touch ? 'finger' : 'mouse'}, also while the window changes its size`, async () => {
    const { page, context, wrong } = await arranging({ width: 1366, height: 768 }, touch)
    try {
      await pick(page, 'Corsair Xeneon Edge')
      const frame = await inside(page)
      const cdp = await context.newCDPSession(page)
      const finger = (type: string, touchPoints: object[]) => cdp.send('Input.dispatchTouchEvent', { type: type as 'touchStart', touchPoints: touchPoints as { x: number; y: number }[] })
      const go = async (x: number, y: number, first = false) => {
        if (touch) await finger(first ? 'touchStart' : 'touchMove', [{ x, y }])
        else await page.mouse.move(x, y, { steps: first ? 1 : 10 }).then(() => (first ? page.mouse.down() : undefined))
        await drawn(page)
      }
      const up = () => (touch ? finger('touchEnd', []) : page.mouse.up())
      const seen = async (name: string) => (await frame.locator(`.${name} .sheet`).boundingBox())!
      const start = await tiles(frame)

      const from = await seen('waiting')
      const [x, y] = [from.x + 15, from.y + 15]
      await go(x, y, true)
      await go(x + 420, y + 60)
      const held = await seen('waiting')
      assert.ok(Math.hypot(held.x - from.x - 420, held.y - from.y - 60) < 1, `${held.x - from.x} and ${held.y - from.y} for 420 and 60`)
      const lying = await tiles(frame)
      assert.notDeepEqual(lying.crew, start.crew, 'the others make room')
      // Drawn smaller or larger, nothing within changes.
      const lines = (await picture(frame)).join('\n')
      for (const size of [{ width: 1100, height: 600 }, { width: 1900, height: 1000 }]) {
        await page.setViewportSize(size)
        await page.waitForFunction((wide) => Math.abs(document.querySelector('iframe')!.getBoundingClientRect().right - wide) < 40, size.width)
        assert.deepEqual(await tiles(frame), lying)
        assert.equal((await picture(frame)).join('\n'), lines)
      }
      await page.setViewportSize({ width: 1366, height: 768 })
      await go(x, y)
      await up()
      assert.deepEqual(await tiles(frame), start)

      const crew = await seen('crew')
      const [cx, cy] = [crew.x + crew.width - 15, crew.y + crew.height - 15]
      await go(cx, cy, true)
      await go(cx - 100, cy - 80)
      const smaller = await seen('crew')
      assert.ok(Math.hypot(smaller.x + smaller.width - crew.x - crew.width + 100, smaller.y + smaller.height - crew.y - crew.height + 80) < 1)
      await up()
      const after = await tiles(frame)
      assert.ok(after.crew[2] < start.crew[2] && after.crew[3] < start.crew[3])
      await page.getByRole('button', { name: 'Done', exact: true }).click()
      await page.getByRole('button', { name: 'Arrange', exact: true }).click()
      assert.deepEqual(await tiles(await inside(page)), after)
      assert.deepEqual(wrong, [])
    } finally {
      await context.close()
    }
  })

test('from a screen to a widget and back the arrangement stays, without a bar in either', async () => {
  const { page, context, wrong } = await arranging()
  try {
    await pick(page, 'Corsair Xeneon Edge')
    let frame = await inside(page)
    const off = (await frame.locator('.crew .off').boundingBox())!
    await page.mouse.click(off.x + off.width / 2, off.y + off.height / 2)
    await pick(page, 'Widget, Large')
    await page.locator('iframe[src*="widget"].shown').waitFor()
    frame = await inside(page)
    assert.equal(await frame.locator('.line').count(), 0)
    assert.equal(await frame.locator('.tile').count(), 5)
    await pick(page, 'Corsair Xeneon Edge')
    await page.locator('iframe[src*="board"].shown').waitFor()
    frame = await inside(page)
    assert.equal(await frame.locator('.line').count(), 0)
    assert.equal(await frame.locator('.tile').count(), 5)
    assert.deepEqual(wrong, [])
  } finally {
    await context.close()
  }
})

test('by key alone: a screen is chosen and turned, a card moved, put back, taken off and added, and all is undone', async () => {
  const { page, context, wrong } = await arranging()
  try {
    const press = async (target: ReturnType<Page['locator']>) => (await target.focus(), page.keyboard.press('Enter'))
    await press(page.getByRole('button', { name: /^Lay out for/ }))
    await press(page.locator('#size .row').filter({ hasText: 'ZenScreen' }))
    let frame = await inside(page)
    assert.equal(await frame.evaluate(() => innerWidth), 1920)
    await press(page.getByRole('button', { name: 'Portrait', exact: true }))
    await frame.waitForFunction(() => innerWidth === 1080)
    await drawn(page)
    const start = await tiles(frame)
    await frame.locator('.waiting .move').focus()
    await page.keyboard.press('ArrowDown')
    const moved = await tiles(frame)
    assert.ok(moved.waiting[1] > start.waiting[1] + 100)
    await page.keyboard.press('Escape')
    assert.deepEqual(await tiles(frame), start)
    await press(frame.locator('.crew .off'))
    assert.equal(await frame.locator('.tile').count(), 5)
    await press(page.getByRole('button', { name: 'Add card', exact: true }))
    await press(page.locator('#tray .row').filter({ hasText: 'Agents' }))
    assert.equal(await frame.locator('.tile').count(), 6)
    await frame.locator('.waiting .move').focus()
    await page.keyboard.press('Escape')
    await press(page.getByRole('button', { name: 'Discard', exact: true }))
    await page.getByRole('button', { name: 'Arrange', exact: true }).waitFor()
    assert.equal(await page.locator('iframe').count(), 0)
    assert.equal(await page.locator('.tile').count(), 6)
    // In this window the board goes with it, as ever.
    await press(page.getByRole('button', { name: 'Arrange', exact: true }))
    await page.getByRole('button', { name: 'Lay out for this window', exact: true }).waitFor()
    assert.deepEqual(wrong, [])
  } finally {
    await context.close()
  }
})
