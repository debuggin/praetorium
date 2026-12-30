// Light or dark: the boards have a choice of their own, apart from that of the other pages.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { BrowserContext, BrowserContextOptions, Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

const cards = [['waiting', 0, 0, 3, 6], ['day', 0, 6, 3, 6], ['crew', 3, 0, 3, 12], ['queue', 6, 0, 3, 4], ['list:next', 6, 4, 3, 8], ['load', 9, 0, 3, 12]].map(([source, x, y, w, h]) => ({ source, x, y, w, h }))
const board = { id: 'f1', name: 'Lantern', cards }
const GROUND = { dark: 'rgb(11, 11, 12)', light: 'rgb(239, 236, 229)' }
type Theme = keyof typeof GROUND

async function browser(use: (context: BrowserContext, open: (address: string) => Promise<Page>) => Promise<void>, more: BrowserContextOptions = {}) {
  const context = await site.browser.newContext({ hasTouch: true, reducedMotion: 'reduce', viewport: { width: 2560, height: 720 }, colorScheme: 'dark', ...more })
  const wrong: string[] = []
  try {
    await context.request.post(`${site.url}api/boards/change`, { data: { board } })
    await use(context, async (address) => {
      const page = await context.newPage()
      page.setDefaultTimeout(8000)
      page.on('pageerror', (e) => wrong.push(e.message))
      await page.goto(site.url + address)
      await page.locator(/board/.test(address.split('?board=')[0]) ? '.crew .entry' : '.place > *').first().waitFor()
      return page
    })
    assert.deepEqual(wrong, [])
  } finally {
    await context.close()
  }
}
/** What is drawn, and not only what is written down. */
const looks = async (page: Page, theme: Theme) => {
  // The browser tells a page of the machine's change with the next picture.
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), theme)
  assert.equal(await page.evaluate(() => getComputedStyle(document.body).backgroundColor), GROUND[theme])
}
const bar = (page: Page) => page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
const button = (page: Page) => page.getByRole('button', { name: /^Light or dark/ })
async function choose(page: Page, name: string) {
  await button(page).tap()
  await page.locator('#light').getByRole('button', { name, exact: true }).tap()
  await page.locator('#light').waitFor({ state: 'hidden' })
}
const own = '?app=1#/board/f1'
const slider = (page: Page) => page.locator('#light input[type=range]')
const ink = (page: Page) => page.evaluate(() => getComputedStyle(document.body).color)

test('all three tones dim evenly, ending equally far apart in OKLab', () => browser(async (_, open) => {
  const page = await open(own)
  await bar(page)
  await button(page).tap()
  const steps = await slider(page).evaluate(async (input: HTMLInputElement) => {
    const sample = document.createElement('span')
    input.after(sample)
    const steps = []
    for (let value = 100; value >= 0; value--) {
      input.valueAsNumber = value
      input.dispatchEvent(new Event('input', { bubbles: true }))
      await Promise.resolve()
      steps.push(['--ink', '--ink-2', '--ink-3'].map(tone => {
        sample.style.color = `oklab(from var(${tone}) l a b)`
        return parseFloat(getComputedStyle(sample).color.slice('oklab('.length))
      }))
    }
    return steps
  })
  const [main, second, quiet] = steps.at(-1)!
  assert.ok(main > second && second > quiet, JSON.stringify([main, second, quiet]))
  assert.ok(Math.abs((main - second) - (second - quiet)) < 0.00001)
  for (const [i, [a, b, c]] of steps.entries()) {
    assert.ok(a > b && b > c)
    if (!i) continue
    const [x, y, z] = steps[i - 1]
    assert.ok(x - a > y - b && y - b > z - c && z > c)
    // Each step is the same fraction of the way, to the precision of CSS colour serialisation.
    for (const [j, lightness] of steps[i].entries())
      assert.ok(Math.abs(lightness - (steps[0][j] + (steps[100][j] - steps[0][j]) * i / 100)) < 0.00001)
  }
}))

test('brightness belongs to one board, survives a reload and only shows in the dark', () => browser(async (context, open) => {
  const on = await open(own)
  const bright = await ink(on)
  await bar(on)
  await button(on).tap()
  await slider(on).press('Home')
  const dim = await ink(on)
  assert.notEqual(dim, bright)
  await on.reload()
  await on.locator('.crew .entry').first().waitFor()
  assert.equal(await ink(on), dim)
  await bar(on)
  await button(on).tap()
  assert.equal(await slider(on).inputValue(), '0')
  await on.locator('#light').getByText('Light', { exact: true }).tap()
  await looks(on, 'light')
  assert.equal(await slider(on).count(), 0)
  assert.equal(await ink(on), 'rgb(35, 33, 29)')
  await choose(on, 'System')
  assert.equal(await ink(on), dim)
  await on.emulateMedia({ colorScheme: 'light' })
  await looks(on, 'light')
  assert.equal(await slider(on).count(), 0)
  await on.emulateMedia({ colorScheme: 'dark' })
  await looks(on, 'dark')
  assert.equal(await ink(on), dim)

  const other = { ...board, id: 'f3', name: 'Quay' }
  await context.request.post(`${site.url}api/boards/change`, { data: { board: other } })
  assert.equal(await ink(await open('?app=1#/board/f3')), bright)
  const page = await open('#/board/f1')
  assert.equal(await ink(page), dim)
  for (const address of ['#/tasks', '#/widget/f1', '#/card/agents']) {
    await page.goto(site.url + address)
    await slider(page).waitFor({ state: 'detached' })
    assert.equal(await ink(page), bright)
  }
}))

test("the graph open over a board redraws its canvas text as the board's brightness changes", () => browser(async (context, open) => {
  const on = await open(own)
  await context.addInitScript(() => {
    const canvas = CanvasRenderingContext2D.prototype
    const write = canvas.fillText
    canvas.fillText = function (text, x, y) {
      if (this.fillStyle === '#f1efec') document.body.dataset.bright = text
      if (text === document.body.dataset.bright) document.body.dataset.ink = String(this.fillStyle)
      write.call(this, text, x, y)
    }
  })
  const graph = await open('?app=1#/graph?board=board/f1&project=harbour')
  await graph.waitForFunction(() => document.body.dataset.ink === '#f1efec')
  await bar(on)
  await button(on).click()
  await slider(on).press('Home')
  await graph.waitForFunction(() => document.body.dataset.ink === '#b4b2af')
  await slider(on).press('End')
  await graph.waitForFunction(() => document.body.dataset.ink === '#f1efec')
}))

test("the board's switch changes the board at once and no other page, the page's the other way round, and both last", () => browser(async (_, open) => {
  const [page, on] = [await open('#/tasks'), await open(own)]
  await looks(page, 'dark'), await looks(on, 'dark')
  await bar(on)
  assert.equal(await button(on).textContent(), 'System', 'nobody has chosen yet')
  await choose(on, 'Light')
  await looks(on, 'light'), await looks(page, 'dark')
  assert.equal(await button(on).textContent(), 'Light')
  assert.ok((await on.locator('.drawer').evaluate((one) => one.getBoundingClientRect().bottom)) > 0, 'the bar stays')
  await page.reload(), await on.reload()
  await looks(page, 'dark'), await looks(on, 'light')

  await choose(page, 'Light')
  await bar(on)
  await choose(on, 'Dark')
  await looks(page, 'light'), await looks(on, 'dark')
  await page.reload(), await on.reload()
  await looks(page, 'light'), await looks(on, 'dark')
  await choose(page, 'System')
  await looks(page, 'dark'), await looks(on, 'dark')
}))

test('with System a board follows the machine at once, and a chosen one does not', () => browser(async (_, open) => {
  const on = await open(own)
  await on.emulateMedia({ colorScheme: 'light' })
  await looks(on, 'light')
  await on.emulateMedia({ colorScheme: 'dark' })
  await looks(on, 'dark')
  await bar(on)
  await choose(on, 'Dark')
  await on.emulateMedia({ colorScheme: 'light' })
  await looks(on, 'dark')
  await choose(on, 'System')
  await looks(on, 'light')
}))

test('what is opened from a board looks as the board does, also after a new load', () => browser(async (_, open) => {
  const on = await open(own)
  await bar(on)
  await choose(on, 'Light')
  await on.touchscreen.tap(1000, 600)
  await on.locator('.crew .entry').first().tap()
  await on.locator('.panel').waitFor()
  await looks(on, 'light')
  await on.locator('.crew .entry').first().tap()
  await on.locator('.panel').waitFor({ state: 'detached' })
  await on.locator('.queue a.pill').first().tap()
  const back = on.getByRole('link', { name: 'Go back', exact: true })
  await back.waitFor()
  await looks(on, 'light')
  await on.reload()
  await back.waitFor()
  await looks(on, 'light')
  await back.tap()
  await on.locator('.crew .entry').first().waitFor()
  await looks(on, 'light')
}))

test('in an ordinary window the bar of a board has the switch of the boards, and the menu that of the pages', () => browser(async (_, open) => {
  const page = await open('#/board/f1')
  await choose(page, 'Light')
  await looks(page, 'light')
  await page.goto(`${site.url}#/tasks`)
  await page.locator('nav[aria-label=Views]').waitFor()
  await looks(page, 'dark')
  assert.match((await button(page).getAttribute('aria-label'))!, /System$/)
  await page.goBack()
  await page.locator('.crew .entry').first().waitFor()
  await looks(page, 'light')
}))

test('in the bar of a board the switch and its three choices are large enough for a finger', () => browser(async (_, open) => {
  for (const [width, height] of [[2560, 720], [720, 2560]]) {
    const on = await open(own)
    await on.setViewportSize({ width, height })
    await bar(on)
    const all = [button(on)]
    await button(on).tap()
    for (const name of ['System', 'Light', 'Dark']) all.push(on.locator('#light').getByRole('button', { name, exact: true }))
    for (const one of all) {
      const box = (await one.boundingBox())!
      assert.ok(box.width >= 44 && box.height >= 44 && box.x >= 0 && box.x + box.width <= width && box.y >= 0 && box.y + box.height <= height, JSON.stringify(box))
    }
  }
}))

test('while a board is arranged for a screen its outline looks as the boards do', () => browser(async (context, open) => {
  await context.addInitScript(() => localStorage.setItem('light-or-dark.boards', 'light'))
  const named = { ...board, id: 'f2', name: 'Beacon', screen: { name: 'Corsair Xeneon Edge', width: 2560, height: 720 } }
  await context.request.post(`${site.url}api/boards/change`, { data: { board: named } })
  const page = await open('#/board/f2')
  await page.getByRole('button', { name: 'Arrange', exact: true }).tap()
  await page.locator('iframe.shown').waitFor()
  const frame = (await (await page.locator('iframe').elementHandle())!.contentFrame())!
  assert.equal(await frame.evaluate(() => getComputedStyle(document.body).backgroundColor), GROUND.light)
}))

test('a widget is dark as ever, whatever is chosen for the boards', () => browser(async (context, open) => {
  await context.addInitScript(() => localStorage.setItem('light-or-dark.boards', 'light'))
  await looks(await open('#/widget/f1?n=board'), 'dark')
}, { colorScheme: 'light' }))

for (const [address, name] of [[own, 'light-or-dark.boards'], ['#/tasks', 'light-or-dark']])
  test(`${address} draws nothing before it knows its colours`, () => browser(async (context, open) => {
    await context.addInitScript((name) => {
      localStorage.setItem(name, 'light')
      new MutationObserver((_, all) => document.documentElement?.dataset.theme && (Object.assign(window, { known: performance.now() }), all.disconnect())).observe(document, { subtree: true, childList: true, attributes: true })
    }, name)
    // A slow way to the program leaves time for a first picture without it.
    await context.route('**/assets/*.js', async (route) => { await new Promise((done) => setTimeout(done, 400)); await route.continue() })
    const page = await open(address)
    await looks(page, 'light')
    // The browser tells of its first picture a while after it.
    await page.waitForFunction(() => performance.getEntriesByName('first-paint').length)
    const { known, first } = await page.evaluate(() => ({ known: (window as unknown as { known: number }).known, first: performance.getEntriesByName('first-paint')[0].startTime }))
    assert.ok(first >= known, `drawn at ${first}, known at ${known}`)
  }))
