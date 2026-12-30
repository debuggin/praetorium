// What comes and goes on a board: the details as a card over the others, the cards themselves, and a page in their place.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { BrowserContextOptions, Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

const laid = (all: [string, number, number, number, number][]) => all.map(([source, x, y, w, h]) => ({ source, x, y, w, h }))
const edge = { name: 'Corsair Xeneon Edge', width: 2560, height: 720 }
const boards = [
  { id: 'c1', name: 'Quay', screen: edge, cards: laid([['waiting', 0, 0, 3, 5], ['day', 0, 5, 3, 7], ['crew', 3, 0, 3, 12], ['queue', 6, 0, 3, 5], ['list:next', 6, 5, 3, 7], ['load', 9, 0, 3, 7], ['list:loaded', 9, 7, 3, 5]]) },
  { id: 'c2', name: 'Pier', cards: laid([['crew', 0, 0, 12, 6], ['queue', 0, 6, 12, 6]]) },
]
const own = '?app=1#/board/c1'
async function open(address: string, use: (page: Page) => Promise<void>, more: BrowserContextOptions = {}) {
  const context = await site.browser.newContext({ hasTouch: true, viewport: { width: 2560, height: 720 }, ...more })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  const wrong: string[] = []
  page.on('pageerror', (e) => wrong.push(e.message))
  try {
    for (const board of boards) await page.request.post(`${site.url}api/boards/change`, { data: { board } })
    await page.goto(address === 'about:blank' ? address : site.url + address)
    await use(page)
    assert.deepEqual(wrong, [])
  } finally {
    await context.close()
  }
}
/** Until nothing moves. What has just come begins with the next picture, so two of them have to be still. */
const still = (page: Page) => page.evaluate(async () => {
  for (let quiet = 0; quiet < 2; quiet = document.getAnimations().some((one) => one.playState === 'running') ? 0 : quiet + 1) await new Promise(requestAnimationFrame)
})
const ready = async (page: Page) => (await page.locator('.crew .entry').nth(1).waitFor(), await page.locator('.queue .row').first().waitFor(), await still(page))
/** Everything that moves does so this many times slower, so that one can look at it on the way. */
async function slower(page: Page, times: number) {
  const session = await page.context().newCDPSession(page)
  await session.send('Animation.enable')
  await session.send('Animation.setPlaybackRate', { playbackRate: 1 / times })
}
const boxes = (page: Page, of: string) => page.locator(of).evaluateAll((all) => all.map((one) => { const { left, top, right, bottom } = one.getBoundingClientRect(); return [left, top, right, bottom] }))
const chosen = (page: Page) => page.locator('.tile [aria-current=true], .column [aria-current=true]').count()
/** Where the left edge of the details is in each picture that is drawn. */
const watch = (page: Page) => page.evaluate(() => {
  const seen: number[] = []
  Object.assign(window, { seen })
  const look = () => {
    const panel = document.querySelector('.panel')
    if (panel) seen.push(panel.getBoundingClientRect().left)
    requestAnimationFrame(look)
  }
  requestAnimationFrame(look)
})
const seen = (page: Page) => page.evaluate(() => (window as unknown as { seen: number[] }).seen.splice(0))

/** Hold the slide partway in. It can go all the way out before the tap or Back returns to the test. */
const midway = (page: Page, selector: string) => page.waitForFunction((selector) => {
  const one = document.querySelector<HTMLElement>(selector)
  if (!one || one.getBoundingClientRect().left >= 2200) return
  const slide = one.getAnimations().find((move) => move.playState === 'running' && Number(move.currentTime) > 0)
  if (!slide) return
  slide.pause()
  const turn = { inert: false }
  one.addEventListener('outrostart', () => (turn.inert = one.isConnected && one.matches(selector) && one.inert), { once: true })
  return turn
}, selector)

test('the details lie on the lines of the cards and are one and a half of them wide', () => open(own, async (page) => {
  await ready(page)
  const cards = await boxes(page, '.tile .stand')
  await page.locator('.crew .entry').first().tap()
  await page.locator('.panel').waitFor()
  await still(page)
  const [[left, top, right, bottom]] = await boxes(page, '.panel .base')
  assert.deepEqual([top, right, bottom], [Math.min(...cards.map((one) => one[1])), Math.max(...cards.map((one) => one[2])), Math.max(...cards.map((one) => one[3]))])
  assert.equal(right - left, 1.5 * (cards[0][2] - cards[0][0]))
  const look = (of: string) => page.locator(of).first().evaluate((one) => { const { borderRadius, borderTopColor, borderLeftColor, backgroundColor } = getComputedStyle(one); return { borderRadius, borderTopColor, borderLeftColor, backgroundColor } })
  assert.deepEqual(await look('.panel .base'), await look('.tile .stand'))
  assert.deepEqual(await boxes(page, '.tile .stand'), cards, 'the cards stand still')
}))

test('where a board is drawn smaller the details keep to its lines, and with one column they have its width', async () => {
  await open('#/board/c1', async (page) => {
    await ready(page)
    const cards = await boxes(page, '.tile .stand')
    await page.locator('.crew .entry').first().tap()
    await page.locator('.panel').waitFor()
    await still(page)
    const [[left, top, right, bottom]] = await boxes(page, '.panel .base')
    const lines = [Math.min(...cards.map((one) => one[1])), Math.max(...cards.map((one) => one[2])), Math.max(...cards.map((one) => one[3]))]
    for (const [n, at] of [top, right, bottom].entries()) assert.ok(Math.abs(at - lines[n]) < 0.5, `${[top, right, bottom]} on ${lines}`)
    assert.ok(Math.abs(right - left - 1.5 * (cards[0][2] - cards[0][0])) < 1, `${right - left}`)
  }, { viewport: { width: 1900, height: 1000 } })
  await open('?app=1#/board/c2', async (page) => {
    await ready(page)
    await page.locator('.crew .entry').first().tap()
    await page.locator('.panel').waitFor()
    await still(page)
    assert.deepEqual(await boxes(page, '.panel .base'), [[12, 12, 1388, 888]])
  }, { viewport: { width: 1400, height: 900 } })
})

for (const [where, address, row] of [['a board', own, '.crew .entry'], ['the list on a board', '?app=1#/tasks?board=board/c1', '.column .task'], ['Tasks', '#/tasks', '.column .task']])
  test(`on ${where} the details slide in and out, and end exactly in their place`, () => open(address, async (page) => {
    const first = page.locator(row).first()
    await first.waitFor()
    await still(page)
    // So that pictures are drawn on the way on a busy machine as well.
    await slower(page, 5)
    await watch(page)
    await first.tap()
    await page.locator('.panel').waitFor()
    await still(page)
    const come = await seen(page)
    const home = (await boxes(page, '.panel'))[0][0]
    const between = (all: number[]) => all.filter((x) => x > home + 1 && x < 2560 - 1).length
    assert.ok(between(come) > 0, `${come}`)
    assert.ok(come.every((x, n) => !n || x <= come[n - 1]), `only to the left: ${come}`)
    assert.equal(come.at(-1), home)
    await first.tap()
    await page.locator('.panel').waitFor({ state: 'detached' })
    const go = await seen(page)
    assert.ok(between(go) > 0, `${go}`)
    assert.ok(go.every((x, n) => !n || x >= go[n - 1]), `only to the right: ${go}`)
  }))

for (const how of ['touch', 'mouse'])
  test(`by ${how}: a second tap lets go of the row, and another row changes what the details show`, () => open(own, async (page) => {
    await ready(page)
    const at = page.url()
    const tap = (n: number) => (how === 'touch' ? page.locator('.crew .entry').nth(n).tap() : page.locator('.crew .entry').nth(n).click())
    await tap(0)
    await page.locator('.panel').waitFor()
    await still(page)
    const title = await page.locator('.panel h1').textContent()
    await page.locator('.panel').evaluate((one) => (one.dataset.same = 'yes'))
    await watch(page)
    const home = (await boxes(page, '.panel'))[0][0]
    await tap(1)
    await page.waitForFunction((was) => document.querySelector('.panel h1')?.textContent !== was, title)
    await page.waitForTimeout(400)
    assert.ok((await seen(page)).every((x) => x === home), 'the card itself stands')
    assert.equal(await page.locator('.panel[data-same]').count(), 1)
    await tap(1)
    await page.locator('.panel').waitFor({ state: 'detached' })
    assert.equal(await chosen(page), 0)
    assert.equal(page.url(), at)
  }))

test('two clicks of a mouse take a word and leave the details open', () => open(own, async (page) => {
  await ready(page)
  await page.locator('.crew .entry').first().dblclick({ position: { x: 60, y: 24 } })
  await page.waitForTimeout(500)
  assert.equal(await page.locator('.panel').count(), 1)
  assert.ok((await page.evaluate(() => getSelection()!.toString().trim())).length > 0)
}))

test('the way in can be turned round in the middle', () => open(own, async (page) => {
  await ready(page)
  await slower(page, 20)
  const row = page.locator('.crew .entry').first()
  await row.tap()
  const panel = await midway(page, '.panel')
  await watch(page)
  await row.tap()
  await page.waitForFunction((panel) => panel!.inert, panel)
  await page.waitForFunction(() => { const { seen } = window as unknown as { seen: number[] }; return seen.at(-1)! - Math.min(...seen) > 100 })
  const all = await seen(page)
  const turn = all.indexOf(Math.min(...all))
  assert.ok(all[turn] > 1620, `it had not arrived: ${all[turn]}`)
  assert.ok(all.slice(turn).every((x, n, rest) => !n || (x >= rest[n - 1] && x - rest[n - 1] < 200)), `it goes back from there: ${all}`)
}))

test('one can go back while the list still comes, and the board stands as before', () => open(own, async (page) => {
  await ready(page)
  const home = await boxes(page, '.tile')
  await slower(page, 20)
  await page.locator('.queue a.pill').first().tap()
  await page.locator('.way-back .pill').waitFor({ state: 'attached' })
  const list = await midway(page, '.place.over')
  await page.goBack()
  await page.waitForFunction((list) => list!.inert, list)
  await slower(page, 1)
  await still(page)
  await page.waitForFunction(() => document.querySelectorAll('.place').length === 1)
  assert.deepEqual(await boxes(page, '.tile'), home)
  await page.setViewportSize({ width: 2400, height: 700 })
  await page.waitForFunction(() => document.querySelector('.place')!.getBoundingClientRect().width === 2400)
  // And the next way out is a whole one.
  await page.locator('.queue a.pill').first().tap()
  await page.locator('.tile').first().waitFor({ state: 'detached' })
  await still(page)
  assert.equal(await page.locator('.place').count(), 1)
}))

test('each card comes from the edge or corner it is nearest to, and goes out there', () => open(own, async (page) => {
  await ready(page)
  const home = await boxes(page, '.tile')
  const sides = { waiting: [-1, -1], day: [-1, 1], crew: [0, 1], queue: [0, -1], 'list:next': [0, 1], load: [1, -1], 'list:loaded': [1, 1] }
  const where = () => page.locator('.tile').evaluateAll((all) => Object.fromEntries(all.map((one) => {
    const [x = 0, y = 0] = getComputedStyle(one).translate.split(' ').map((n) => Number.parseFloat(n) || 0)
    return [(one as HTMLElement).dataset.glide, [Math.sign(Math.round(x)), Math.sign(Math.round(y))]]
  })))
  const moving = () => page.waitForFunction(() => [...document.querySelectorAll('.tile')].every((one) => one.getAnimations().some((all) => Number(all.currentTime) > 0 && Number(all.effect!.getComputedTiming().duration) > 0)))
  await slower(page, 40)
  await page.locator('.queue a.pill').first().tap()
  await page.locator('.place.over').waitFor({ state: 'attached' })
  await moving()
  assert.deepEqual(await where(), sides, 'on the way out')
  const stood = await page.locator('.tile').evaluateAll((all) => all.map((one) => [(one as HTMLElement).offsetWidth, (one as HTMLElement).offsetHeight]))
  assert.deepEqual(stood, home.map(([left, top, right, bottom]) => [right - left, bottom - top]), 'they keep their size')
  await slower(page, 1)
  await page.locator('.tile').first().waitFor({ state: 'detached' })
  await still(page)
  await slower(page, 40)
  await page.getByRole('link', { name: 'Go back', exact: true }).tap()
  await page.locator('.crew .entry').first().waitFor({ state: 'attached' })
  await moving()
  assert.deepEqual(await where(), sides, 'on the way in')
  await slower(page, 1)
  await still(page)
  assert.deepEqual(await boxes(page, '.tile'), home)
  await page.waitForFunction(() => document.querySelectorAll('.place').length === 1)
  // Opening the board is the same.
  await page.goto('about:blank')
  await slower(page, 40)
  await page.goto(site.url + own)
  await page.locator('.crew .entry').first().waitFor({ state: 'attached' })
  await moving()
  assert.deepEqual(await where(), sides, 'on opening')
}))

test('a card is tapped while the cards still move', () => open(own, async (page) => {
  await ready(page)
  await page.locator('.queue a.pill').first().tap()
  await page.locator('.tile').first().waitFor({ state: 'detached' })
  await still(page)
  await slower(page, 20)
  await page.getByRole('link', { name: 'Go back', exact: true }).tap()
  await page.waitForFunction(() => (document.querySelector('.crew .entry')?.getBoundingClientRect().bottom ?? 9999) < 700)
  const [[left, top]] = await boxes(page, '.crew .entry >> nth=0')
  await page.touchscreen.tap(left + 100, top + 20)
  await page.locator('.panel').waitFor({ state: 'attached' })
  assert.ok(await page.evaluate(() => document.querySelector('.tile')!.getAnimations().length > 0), 'they were still moving')
}))

/** Counts what begins to move from here on. */
const count = () => {
  const started: string[] = []
  Object.assign(window, { started })
  const animate = Element.prototype.animate
  Element.prototype.animate = function (...all) {
    if (Number((all[1] as KeyframeAnimationOptions).duration)) started.push(this.className)
    return animate.apply(this, all)
  }
}
const started = (page: Page) => page.evaluate(() => (window as unknown as { started: string[] }).started)

test('news moves no card', () => open(own, async (page) => {
  await ready(page)
  await page.evaluate(count)
  const [board] = boards
  assert.ok((await page.request.post(`${site.url}api/boards/change`, { data: { was: board, board: { ...board, name: 'Mole' } } })).ok())
  await page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
  await page.getByRole('heading', { name: 'Mole', exact: true }).waitFor()
  assert.deepEqual((await started(page)).filter((name) => /tile|panel|place/.test(name)), [])
  await page.request.post(`${site.url}api/boards/change`, { data: { was: { ...board, name: 'Mole' }, board } })
}))

test('with less movement asked for nothing moves', () => open('about:blank', async (page) => {
  await page.addInitScript(count)
  await page.goto(site.url + own)
  await ready(page)
  await page.locator('.crew .entry').first().tap()
  await page.locator('.panel').waitFor()
  await page.locator('.crew .entry').first().tap()
  await page.locator('.panel').waitFor({ state: 'detached' })
  await page.locator('.queue a.pill').first().tap()
  await page.locator('.place.over').waitFor()
  await page.getByRole('link', { name: 'Go back', exact: true }).tap()
  await page.locator('.crew .entry').first().waitFor()
  assert.deepEqual(await started(page), [])
}, { reducedMotion: 'reduce' }))

const views = ['start', 'agents', 'history', 'tasks', 'graph', 'progress', 'objects', 'memories', 'code', 'usage']
for (const [name, viewport] of Object.entries({ 'the Xeneon Edge': { width: 2560, height: 720 }, 'one upright': { width: 720, height: 2560 }, 'a tablet': { width: 1180, height: 820 }, 'an upright tablet': { width: 820, height: 1180 }, 'a phone': { width: 390, height: 844 }, 'a phone on its side': { width: 844, height: 390 } }))
  test(`on ${name} Go back stands at the bottom left of every view, over nothing, and leads to the board`, () => open(own, async (page) => {
    for (const [n, view] of views.entries()) {
      await page.goto(`${site.url}?app=1&n=${n}#/${view}?board=board/c1`)
      const back = page.getByRole('link', { name: 'Go back', exact: true })
      await back.waitFor()
      await page.locator('.place > *').first().waitFor()
      const look = async (says: string) => {
        await still(page)
        const [[left, top, right, bottom]] = await boxes(page, '.way-back .pill')
        assert.ok(right - left >= 44 && bottom - top >= 44, `${view}: ${right - left} by ${bottom - top}`)
        assert.deepEqual([left, viewport.height - bottom], [12, 12], view)
        const under = await page.evaluate(([left, top, right, bottom]) => {
          const [xs, ys] = [[left + 1, (left + right) / 2, right - 1], [top + 1, (top + bottom) / 2, bottom - 1]]
          const all = xs.flatMap((x) => ys.flatMap((y) => document.elementsFromPoint(x, y)))
          return [...new Set(all)].filter((one) => one.closest('.place, .panel') && !one.matches('.place, .view')).map((one) => one.outerHTML.slice(0, 80))
        }, [left, top, right, bottom])
        assert.deepEqual(under, [], `${view} ${says}`)
      }
      await look('by itself')
      if (view === 'tasks' || view === 'agents') {
        await page.locator('.place .row[data-in]').first().tap()
        await page.locator('.panel').waitFor()
        await look('with details')
      }
      await back.tap()
      await page.waitForURL(/#\/board\/c1$/)
      await page.locator('.tile').first().waitFor()
    }
  }, { viewport, isMobile: true, reducedMotion: 'reduce' }))
