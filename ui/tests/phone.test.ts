// The pages on phones and tablets, with Chrome's device emulation: nothing is cut off, a finger hits everything, all can
// be read, and the ways in and out, the graph and the tooltip answer to touch.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'
import { PAGES } from './survey.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

const SIZES = { phone: [390, 844], 'small phone': [360, 740], 'phone on its side': [844, 390], tablet: [820, 1180], 'tablet on its side': [1180, 820] } as const
type Size = keyof typeof SIZES

async function on(size: Size, address: string, look: (page: Page) => Promise<void>, begin?: () => void) {
  const [width, height] = SIZES[size]
  const context = await site.browser.newContext({ viewport: { width, height }, isMobile: true, hasTouch: true })
  try {
    const page = await context.newPage()
    const wrong: string[] = []
    page.on('pageerror', (e) => wrong.push(e.message))
    if (begin) await page.addInitScript(begin)
    await page.goto(site.url + address)
    await page.locator('main .place > *').first().waitFor({ state: 'attached' })
    await page.waitForTimeout(800)
    await look(page)
    assert.deepEqual(wrong, [])
  } finally {
    await context.close()
  }
}
/** Two fingers or one, as the screen tells them. */
async function fingers(page: Page) {
  const cdp = await page.context().newCDPSession(page)
  const send = (type: 'touchStart' | 'touchMove' | 'touchEnd', all: [number, number][]) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: all.map(([x, y], id) => ({ x, y, id })) })
  return {
    send,
    async long(x: number, y: number) {
      await send('touchStart', [[x, y]])
      await page.waitForTimeout(700)
      await send('touchEnd', [])
      await page.waitForTimeout(100)
    },
  }
}

/** What a finger would miss, what is too small to read, and what stands outside of the screen. */
const faults = (page: Page) =>
  page.evaluate(async () => {
    // A row that goes to its new place passes over others for that moment.
    for (let all; (all = document.getAnimations().filter((one) => one.playState === 'running' && one.effect!.getComputedTiming().endTime !== Infinity)).length; ) await Promise.allSettled(all.map((one) => one.finished))
    const found = new Set<string>()
    const name = (element: Element) => element.tagName.toLowerCase() + [...element.classList].filter((name) => !name.startsWith('svelte-')).map((name) => `.${name}`).join('')
    // Links within a sentence are as high as its lines, and bars and cells are part of a picture.
    const targets = [...document.querySelectorAll<HTMLElement>('a, button, select, input, summary')].filter((one) => !one.closest('.rich, .entry, svg'))
    if (document.documentElement.scrollWidth > innerWidth) found.add(`the page is ${document.documentElement.scrollWidth} wide`)
    for (const target of targets) {
      if (!target.checkVisibility({ visibilityProperty: true })) continue
      target.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' })
      const box = target.getBoundingClientRect()
      if (!box.width) continue
      const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
      const hits = (dx: number, dy: number) => {
        // On whole points: Chrome looks a part of a point below the next one, which is the neighbour's already.
        const inward = (at: number, by: number) => (by < 0 ? Math.ceil(at + by) : by > 0 ? Math.floor(at + by) : at)
        const [px, py] = [inward(x, dx), inward(y, dy)]
        const hit = document.elementFromPoint(px, py)
        return !!hit && (target.contains(hit) || !!hit.closest('label')?.contains(target))
      }
      // Docked rows are 38 high. The phone's popover still has full-size targets.
      const edge = target.matches('aside.scroll button.part') ? 18 : 21
      if (!hits(0, 0)) found.add(`${name(target.parentElement!)} > ${name(target)} cannot be reached`)
      else if (![[0, -edge], [0, edge], [-21, 0], [21, 0]].every(([dx, dy]) => hits(dx, dy))) found.add(`${name(target.parentElement!)} > ${name(target)} is too small, ${Math.round(box.width)} by ${Math.round(box.height)}`)
    }
    const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
    while (texts.nextNode()) {
      const text = texts.currentNode as Text
      const element = text.parentElement!
      if (!text.data.trim() || !element.checkVisibility() || element.closest('style, script')) continue
      const size = Number.parseFloat(getComputedStyle(element).fontSize)
      if (size < 13.9) found.add(`${name(element.closest('[class]')!)} "${text.data.trim().slice(0, 20)}" has letters of ${size}`)
    }
    return [...found]
  })

/** Pages whose cards are not done yet. They are tried all the same, and what they lack is told. */
const OPEN: Partial<Record<keyof typeof PAGES, string>> = {}

for (const size of Object.keys(SIZES) as Size[])
  for (const [name, address] of Object.entries(PAGES))
    test(`${size}: ${name}`, { todo: OPEN[name as keyof typeof PAGES] }, () => on(size, address, async (page) => assert.deepEqual(await faults(page), [])))

for (const size of ['phone', 'phone on its side'] as const)
  test(`${size}: the menu, what stands beside a view, and the way back`, () =>
    on(size, '#/start', async (page) => {
      await page.locator('nav.bar').getByRole('link', { name: 'Tasks' }).tap()
      await page.waitForURL(/#\/tasks/)
      await page.getByRole('button', { name: 'More' }).tap()
      assert.deepEqual(await faults(page).then((all) => all.filter((one) => one.includes('sheet') || one.includes('menu'))), [])
      await page.locator('#more').getByRole('link', { name: 'Memories' }).tap()
      await page.waitForURL(/#\/memories/)
      assert.equal(await page.locator('#more').isVisible(), false)
      await page.getByRole('button', { name: 'Parts of Memories' }).tap()
      await page.locator('#side').getByText('By exact words').tap()
      await page.waitForURL(/exact=yes/)
      assert.equal(await page.locator('#side').isVisible(), false)
      await page.locator('.memory').first().tap()
      await page.waitForURL(/way=memory/)
      const box = (await page.locator('.panel').boundingBox())!
      assert.ok(box.width > page.viewportSize()!.width - 100, 'a panel has the whole width')
      await page.goBack()
      assert.doesNotMatch(page.url(), /way=/)
      await page.locator('.memory').first().waitFor()
    }))

for (const size of ['phone', 'phone on its side'] as const)
  test(`${size}: More stays More on the pages behind it, and is marked there, as the page is in its list`, () =>
    on(size, '#/start', async (page) => {
      const more = page.locator('nav.bar > button')
      const marked = () => page.locator('nav.bar > [aria-current]').allInnerTexts().then((all) => all.map((one) => one.split('\n')[0]))
      const glyph = await more.locator('svg').innerHTML()
      assert.deepEqual(await marked(), ['Start'])
      await more.tap()
      const names = await page.locator('#more a').allInnerTexts()
      assert.equal(await page.locator('#more a[aria-current]').count(), 0)
      assert.ok(names.length > 4)
      for (const name of names) {
        if (!(await page.locator('#more').isVisible())) await more.tap()
        await page.locator('#more').getByRole('link', { name }).tap()
        await page.getByRole('heading', { name, exact: true, level: 1 }).waitFor()
        assert.deepEqual([await more.innerText(), await more.locator('svg').innerHTML(), await marked()], ['More', glyph, ['More']], name)
        await more.tap()
        assert.deepEqual(await page.locator('#more a').allInnerTexts(), names)
        assert.deepEqual(await page.locator('#more a[aria-current]').allInnerTexts(), [name])
      }
    }))

test('phone: a long touch shows the whole text and opens nothing, a short one opens', () =>
  on('phone', '#/tasks?as=tree', async (page) => {
    const row = page.locator('.task', { hasText: 'A refund is paid out twice' }).first()
    const { x, y, width, height } = (await row.locator('i').boundingBox())!
    await (await fingers(page)).long(x + width / 2, y + height / 2)
    const tip = page.getByRole('tooltip')
    assert.match((await tip.textContent())!, /^Priority \d: /)
    assert.ok(await tip.isVisible())
    assert.doesNotMatch(page.url(), /way=/)
    await row.tap()
    await page.waitForURL(/way=task/)
    assert.equal(await tip.isVisible(), false)
  }))

test('phone: one finger moves the graph, two zoom it, a tap opens, a long touch tells', () =>
  on('phone', '#/graph', async (page) => {
    const { send, long } = await fingers(page)
    const canvas = page.locator('.graph canvas').first()
    const area = (await canvas.boundingBox())!
    const picture = () => canvas.evaluate((canvas: HTMLCanvasElement) => {
      // Where what is in work stands: its colour is the only ember in the picture, stronger or weaker as the boxes are smaller or larger.
      const { data, width, height } = canvas.getContext('2d')!.getImageData(0, 0, canvas.width, canvas.height)
      let [left, right, top, bottom] = [width, 0, height, 0]
      for (let y = 0; y < height; y += 2) for (let x = 0; x < width; x += 2) {
        const n = (y * width + x) * 4
        if (data[n] - data[n + 1] > 25 && data[n] - data[n + 2] > 45 && data[n + 3] > 250) (left = Math.min(left, x)), (right = Math.max(right, x)), (top = Math.min(top, y)), (bottom = Math.max(bottom, y))
      }
      const by = canvas.clientWidth / width
      return { left: left * by, top: top * by, width: (right - left) * by, height: (bottom - top) * by }
    })
    const settled = () => page.waitForTimeout(500)
    const first = await picture()
    const [cx, cy] = [area.x + first.left + first.width / 2, area.y + first.top + first.height / 2]

    await send('touchStart', [[200, area.y + 60]])
    for (let n = 1; n <= 5; n++) await send('touchMove', [[200 - n * 8, area.y + 60 + n * 10]])
    await send('touchEnd', [])
    await settled()
    const moved = await picture()
    assert.ok(Math.abs(moved.left - first.left + 40) < 14 && Math.abs(moved.top - first.top - 50) < 14, JSON.stringify([first, moved]))
    assert.doesNotMatch(page.url(), /way=/, 'moving it opens nothing')

    const middle = [cx - 40, cy + 50]
    await send('touchStart', [[middle[0] - 60, middle[1]], [middle[0] + 60, middle[1]]])
    for (let n = 1; n <= 6; n++) await send('touchMove', [[middle[0] - 60 + n * 5, middle[1]], [middle[0] + 60 - n * 5, middle[1]]])
    await send('touchEnd', [])
    await settled()
    const small = await picture()
    // All that is in work can be seen now, so that it can be measured.
    await send('touchStart', [[140, area.y + 300], [260, area.y + 300]])
    for (let n = 1; n <= 6; n++) await send('touchMove', [[140 + n * 4, area.y + 300], [260 - n * 4, area.y + 300]])
    await send('touchEnd', [])
    await settled()
    const near = await picture()
    assert.ok(Math.abs(near.width / small.width - 0.6) < 0.08, `as much nearer to each other, as much smaller: ${JSON.stringify([small, near])}`)
    assert.doesNotMatch(page.url(), /way=/, 'nor does zooming')

    const on = [area.x + near.left + 5, area.y + near.top + 5] as const
    await long(...on)
    assert.match((await page.getByRole('tooltip').textContent())!, /Groups of ten pay a fifth less|A refund is paid out twice/)
    assert.doesNotMatch(page.url(), /way=/)
    await page.touchscreen.tap(...on)
    await page.waitForURL(/way=task/)
  }))

test('phone: a reference is copied over plain http too, where a page has no clipboard of its own', () =>
  on(
    'phone',
    '#/tasks?way=task:p-8wq2r',
    async (page) => {
      await page.evaluate(() => document.addEventListener('copy', () => ((window as unknown as { was: string }).was = (document.activeElement as HTMLTextAreaElement).value)))
      await page.locator('.panel .tools .copy').tap()
      await page.getByText('Copied:').waitFor()
      assert.match(await page.evaluate(() => (window as unknown as { was: string }).was), /^pensum:harbour\/p-8wq2r "A refund is paid out twice/)
    },
    () => Object.defineProperty(Navigator.prototype, 'clipboard', { get: () => undefined }),
  ))
