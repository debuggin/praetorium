// The pages beside the cards of a board, which plugins bring: a finger takes the whole page along, the dots lead there as well,
// and Arrange chooses them. What the finger does otherwise on a board stays as it is.
import assert from 'node:assert/strict'
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { createServer, type Server } from 'node:http'
import type { AddressInfo } from 'node:net'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { after, before, test } from 'node:test'
import type { BrowserContextOptions, CDPSession, Page, Route } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
let source: Server
let folder: string
let level = 3
let asked: string[] = []
let holdWater: Promise<void> | undefined

const PIER = `
interface = 2
name = "Pier"
[pages.water]
name = "Water"
board = true
[pages.wind]
name = "Wind"
board = true
[pages.menu]
name = "Only in the menu"
[widgets.gauge]
name = "Gauge"
page = "menu"
[details.mark]
name = "Mark"
[sources.gauge]
kind = "http"
url = "http://127.0.0.1:1"
[queries.level]
source = "gauge"
every = 1
path = "/level"
params = { at = "{{at}}" }
values = { at = "text" }
`
const SCRIPT = `
const follow = (praetorium, at, element) => praetorium.live('level', { at }, ({ json }) => (element.querySelector('output').textContent = at + ' ' + json.level))
export const pages = {
  water: (element) => void (element.textContent = 'Water in the menu'),
  wind(element, praetorium) {
    element.innerHTML = '<output></output><p>Wind</p>'
    follow(praetorium, 'wind', element)
  },
}
export const boards = {
  water(element, praetorium) {
    element.innerHTML = '<output></output><p class="words"></p><button class="pill choose">Quay</button><button class="pill gone">Goes</button>' +
      '<div class="wide" style="overflow-x:auto;width:600px"><div style="width:3000px;height:60px">Wide</div></div><div class="own" style="touch-action:none;height:60px">Own</div>' +
      '<div class="high" style="overflow-y:auto;height:200px;width:900px">' + '<p style="height:40px;margin:0">Row</p>'.repeat(60) + '</div>'
    const change = () => {
      element.querySelector('.words').textContent = JSON.stringify(praetorium.words)
      element.dataset.ink = getComputedStyle(element).getPropertyValue('--ink').trim()
      element.dataset.quiet = getComputedStyle(element).getPropertyValue('--ink-3').trim()
    }
    change()
    window.drawn = (window.drawn ?? 0) + 1
    window.touch = praetorium.touch
    window.later = () => praetorium.set({ at: 'later' })
    window.once = () => praetorium.ask('level', { at: 'once' }).then(({ json }) => (window.answered = json.level))
    element.querySelector('.choose').onclick = () => praetorium.set({ at: 'quay' })
    element.querySelector('.gone').addEventListener('touchmove', (event) => event.currentTarget.remove())
    element.append(praetorium.link(praetorium.own('mark', 'one'), 'A mark'))
    element.append(Object.assign(document.createElement('a'), { href: praetorium.page('water', { at: 'here' }), textContent: 'Itself' }))
    follow(praetorium, 'water', element)
    return { change }
  },
}
export const widgets = {
  gauge(element, praetorium) {
    element.innerHTML = '<output></output>'
    follow(praetorium, 'card', element)
  },
}
export const details = { mark: (element) => void (element.textContent = 'The mark itself') }
`

before(async () => {
  source = createServer(async (asks, answer) => {
    const at = new URL(asks.url!, 'http://here').searchParams.get('at')!
    asked.push(at)
    if (at === 'water' && holdWater) await holdWater
    answer.end(JSON.stringify({ level }))
  }).listen(0, '127.0.0.1')
  await new Promise((done) => source.once('listening', done))
  folder = mkdtempSync(join(tmpdir(), 'praetorium-beside-'))
  mkdirSync(join(folder, 'plugins/pier'), { recursive: true })
  writeFileSync(join(folder, 'plugins/pier/plugin.toml'), PIER)
  writeFileSync(join(folder, 'plugins/pier/plugin.js'), SCRIPT)
  cpSync(resolve(import.meta.dirname, '../../examples/plugin'), join(folder, 'plugins/example'), { recursive: true })
  site = await praetorium((port) => {
    writeFileSync(join(folder, 'settings.toml'), `[plugins.example.sources.praetorium]\nurl = 'http://127.0.0.1:${port}'\n[plugins.pier.sources.gauge]\nurl = 'http://127.0.0.1:${(source.address() as AddressInfo).port}'\n`)
    return folder
  })
})
after(async () => {
  source?.close()
  await site?.stop()
  if (folder) rmSync(folder, { recursive: true, force: true })
})

const [WATER, WIND] = ['plugin:pier/water', 'plugin:pier/wind']
const cards = [{ source: 'crew', x: 0, y: 0, w: 4, h: 12 }, { source: 'queue', x: 4, y: 0, w: 4, h: 12 }, { source: 'plugin:pier/gauge', x: 8, y: 0, w: 4, h: 12 }]
const EDGE = { viewport: { width: 2560, height: 720 } }

test('a plugin on a board hears when the text brightness changes', () => on([WATER], async (page, _, id) => {
  await page.goto(site.url + `?app=1#/board/${id}/plugin/pier/water`)
  const water = page.locator('.drawn:has(.words)')
  await water.waitFor()
  assert.equal(await water.getAttribute('data-ink'), '#f1efec')
  assert.equal(await water.getAttribute('data-quiet'), '#8d8b89')
  await page.evaluate(() => dispatchEvent(new Event('praetoriumbar')))
  await page.locator('[popovertarget=light]').tap()
  await page.getByRole('slider', { name: 'Text brightness' }).press('Home')
  assert.equal(await water.getAttribute('data-ink'), '#b4b2af')
  assert.equal(await water.getAttribute('data-quiet'), '#878583')
  assert.equal(await water.evaluate(el => getComputedStyle(el).color), 'rgb(180, 178, 175)')
  await page.goto(site.url + `?app=1#/board/${id}`)
  await page.locator('.crew .entry').first().waitFor()
  assert.equal(await page.evaluate(() => getComputedStyle(document.body).color), 'rgb(180, 178, 175)')
}, { ...EDGE, colorScheme: 'dark' }))

type Finger = { flick: (from: [number, number], by: [number, number], steps: number) => Promise<void>; down: (x: number, y: number) => Promise<void>; to: (x: number, y: number) => Promise<void>; up: () => Promise<void>; session: CDPSession }

let boards = 0
async function on(pages: string[], look: (page: Page, finger: Finger, id: string) => Promise<void>, { boardFirst, ...options }: BrowserContextOptions & { boardFirst?: boolean } = EDGE, address = (id: string) => `?app=1#/board/${id}`) {
  const id = `f${++boards}`
  const context = await site.browser.newContext({ hasTouch: true, reducedMotion: 'reduce', ...options })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  const wrong: string[] = []
  page.on('pageerror', (e) => wrong.push(e.message))
  try {
    const answer = await page.request.post(`${site.url}api/boards/change`, { data: { board: { id, name: `Pier ${id}`, cards, pages } } })
    assert.ok(answer.ok(), await answer.text())
    // A board can have places for its plugins before it knows which plugins there are.
    if (boardFirst) await page.route('**/api/plugins', async (route) => {
      await page.locator('[data-page] .plugin').first().waitFor({ state: 'attached' })
      await route.continue()
    })
    await page.goto(site.url + address(id))
    await page.locator('.crew .entry').first().waitFor()
    const session = await context.newCDPSession(page)
    const send = (type: string, touchPoints: { x: number; y: number }[]) => session.send('Input.dispatchTouchEvent', { type: type as 'touchStart', touchPoints })
    let at = [0, 0]
    await look(page, {
      session,
      // A finger doesn't wait until the page has dealt with where it was.
      async flick([x, y], [dx, dy], steps) {
        const all = [send('touchStart', [{ x, y }])]
        for (let n = 1; n <= steps; n++) {
          await new Promise((done) => setTimeout(done, 90 / steps))
          all.push(send('touchMove', [{ x: x + (dx * n) / steps, y: y + (dy * n) / steps }]))
        }
        all.push(send('touchEnd', []))
        await Promise.all(all)
        await page.waitForTimeout(100)
      },
      down: async (x, y) => void (await send('touchStart', [{ x, y }]), (at = [x, y])),
      async to(x, y) {
        const [a, b] = at
        for (let n = 1; n <= 8; n++) {
          await page.waitForTimeout(16)
          await send('touchMove', [{ x: a + ((x - a) * n) / 8, y: b + ((y - b) * n) / 8 }])
        }
        at = [x, y]
      },
      up: async () => void (await send('touchEnd', [])),
    }, id)
    assert.deepEqual(wrong, [])
  } finally {
    await context.close()
  }
}
/** A stroke whose end is at rest, so that only how far it goes counts. */
async function stroke(page: Page, finger: Finger, [x, y]: [number, number], [dx, dy]: [number, number], before = async () => {}) {
  await finger.down(x, y)
  await finger.to(x + dx, y + dy)
  await before()
  await page.waitForTimeout(150)
  await finger.up()
  await page.waitForTimeout(100)
}
/** How far the cards stand from their place, in points. */
const moved = (page: Page) => page.locator('.crew').evaluate((one) => Math.round(one.getBoundingClientRect().left - 12))
const dots = (page: Page) => page.getByRole('navigation', { name: 'Pages of the board' }).getByRole('button')
const current = (page: Page) => dots(page).evaluateAll((all) => all.findIndex((one) => one.getAttribute('aria-current') === 'page'))
const water = (page: Page) => page.locator(`[data-page="${WATER}"]`)
const bar = (page: Page) => page.locator('.drawer').evaluate((one) => Math.round(one.getBoundingClientRect().bottom))
const bring = async (page: Page) => (await page.evaluate(() => dispatchEvent(new Event('praetoriumbar'))), await page.waitForTimeout(150))

test('the water level arrives even when the news comes before its number', () => on([WATER], async (page, { session }, id) => {
  const release = Promise.withResolvers<void>()
  const first = Promise.withResolvers<Route>()
  const afterNews = async () => {
    const route = await first.promise
    const response = await route.fetch()
    const registration = await response.json()
    assert.deepEqual(registration, { n: registration.n }, 'the source has not answered yet')

    // Let the source answer, but keep the number from the page until it has acted on even later news.
    const news = Promise.withResolvers<void>()
    await session.send('Network.enable')
    session.on('Network.eventSourceMessageReceived', ({ data }) => {
      if (data === `answer ${registration.n}`) news.resolve()
    })
    release.resolve()
    await news.promise
    const { boards } = await (await page.request.get(`${site.url}api/boards`)).json()
    const was = boards.find((one: { id: string }) => one.id === id)
    const changed = await page.request.post(`${site.url}api/boards/change`, { data: { was, board: { ...was, pages: [WATER, WIND] } } })
    assert.ok(changed.ok(), await changed.text())
    await page.getByRole('button', { name: 'Wind', exact: true }).waitFor()
    await route.fulfill({ response })
  }
  holdWater = release.promise
  try {
    await page.route((url) => url.pathname === '/api/plugin/pier/level' && url.searchParams.get('values') === '{"at":"water"}', first.resolve, { times: 1 })
    await dots(page).nth(1).tap()
    await Promise.all([afterNews(), water(page).getByText('water 3').waitFor()])
  } finally {
    release.resolve()
    holdWater = undefined
  }
}))

test('a finger takes the whole page along to the next one, and the other way back to the cards', () => on([WATER, WIND], async (page, finger, id) => {
  await page.getByText('card 3').waitFor()
  assert.deepEqual(await dots(page).evaluateAll((all) => all.map((one) => one.getAttribute('aria-label'))), ['Cards', 'Water', 'Wind'])
  assert.equal(await current(page), 0)
  await stroke(page, finger, [2000, 400], [-1200, 60], async () => {
    assert.equal(await moved(page), -1200, 'the cards go with the finger')
    assert.equal(await water(page).evaluate((one) => one.getBoundingClientRect().left), 2560 - 1200, 'and the page comes beside them')
  })
  assert.equal(await moved(page), -2560)
  assert.equal(await current(page), 1)
  assert.match(page.url(), new RegExp(`#/board/${id}/plugin/pier/water$`))
  assert.equal(await page.evaluate(() => (window as unknown as { touch: boolean }).touch), true)
  await water(page).getByText('water 3').waitFor()
  await stroke(page, finger, [2000, 700], [-1200, 0])
  assert.equal(await current(page), 2)
  await page.getByText('wind 3').waitFor()
  // Beyond the last there is nothing, and nothing moves.
  await stroke(page, finger, [2000, 700], [-1200, 0], async () => assert.equal(await moved(page), -5120))
  await stroke(page, finger, [400, 700], [1200, 0])
  assert.equal(await current(page), 1)
  await stroke(page, finger, [400, 700], [1200, 0])
  assert.equal(await moved(page), 0)
  assert.equal(await current(page), 0)
  assert.match(page.url(), new RegExp(`#/board/${id}$`))
  await stroke(page, finger, [400, 700], [1200, 0], async () => assert.equal(await moved(page), 0, 'nor before the first'))
}, { ...EDGE, boardFirst: true }))

test('let go early it glides back; a quick stroke goes on', () => on([WATER], async (page, finger) => {
  await stroke(page, finger, [2000, 400], [-600, 0], async () => assert.equal(await moved(page), -600))
  assert.equal(await moved(page), 0)
  assert.equal(await current(page), 0)
  // Not as far, but let go in full motion, also when the page hears of a single movement.
  for (const steps of [6, 1]) {
    await finger.flick([2000, 400], [-500, 0], steps)
    assert.equal(await current(page), 1, `${steps} steps`)
    await finger.flick([500, 650], [500, 0], steps)
    assert.equal(await current(page), 0, `back in ${steps}`)
  }
  await finger.flick([2000, 400], [-500, 0], 6)
  // What stands there can be tapped at once.
  await water(page).getByRole('button', { name: 'Quay' }).tap()
  await water(page).getByText('{"at":"quay"}').waitFor()
  // Drawn far and brought back again.
  await finger.down(400, 700)
  await finger.to(1900, 700)
  await finger.to(500, 700)
  await page.waitForTimeout(150)
  await finger.up()
  await page.waitForTimeout(100)
  assert.equal(await current(page), 1)
}))

test('it glides there, and none of that is seen when a board is opened at a page', () => on([WATER], async (page, finger, id) => {
  // We measure the row by the Crew card, which first comes in from the left on its own.
  await page.waitForFunction(() => document.querySelector('.row-of.moves .crew')?.getBoundingClientRect().left === 12)
  // Stop the transition when the tap changes the row, before even the first paint can be missed.
  const row = page.locator('.row-of.moves')
  await row.evaluate((row) => {
    const watch = new MutationObserver(() => {
      const slide = row.getAnimations().find((one) => one instanceof CSSTransition && one.transitionProperty === 'translate')
      if (!slide) return
      watch.disconnect()
      slide.pause()
      slide.currentTime = Number(slide.effect!.getComputedTiming().endTime) / 2
    })
    watch.observe(row, { attributes: true, attributeFilter: ['style'] })
  })
  await dots(page).nth(1).tap()
  const at = await moved(page)
  assert.ok(at < 0 && at > -2560, `on its way: ${at}`)
  await row.evaluate((row) => row.getAnimations().forEach((one) => one.finish()))
  assert.equal(await moved(page), -2560)
  await page.addInitScript(() => {
    const seen: number[] = []
    Object.assign(window, { seen })
    const look = () => {
      const row = document.querySelector('[data-page]')
      if (row) seen.push(Math.round(row.getBoundingClientRect().left))
      requestAnimationFrame(look)
    }
    requestAnimationFrame(look)
  })
  await page.goto(`${site.url}?app=1&again=1#/board/${id}/plugin/pier/water`)
  await water(page).getByText('water 3').waitFor()
  await page.waitForFunction(() => (window as unknown as { seen: number[] }).seen.length && document.querySelector('.row-of.moves')?.getAnimations().length === 0)
  assert.deepEqual(await page.evaluate(() => [...new Set((window as unknown as { seen: number[] }).seen)]), [0])
}, { ...EDGE, reducedMotion: 'no-preference' }))

test('the first direction decides: the bar, a list and a page never move together', () => on([WATER], async (page, finger) => {
  // Down from the upper edge, and only then sideways.
  await finger.down(700, 6)
  await finger.to(710, 120)
  await finger.to(1500, 130)
  assert.equal(await moved(page), 0)
  await finger.up()
  await page.waitForTimeout(100)
  assert.ok((await bar(page)) > 0)
  await finger.down(700, 40)
  await finger.to(700, 2)
  await finger.up()
  await page.waitForTimeout(100)
  assert.equal(await bar(page), 0)
  // Sideways from there, and only then down.
  await stroke(page, finger, [2000, 6], [-1200, 100], async () => assert.equal(await moved(page), -1200))
  assert.equal(await bar(page), 0)
  assert.equal(await current(page), 1)
  const high = water(page).locator('.high')
  const { x, y } = (await high.boundingBox())!
  const scrolled = () => high.evaluate((one) => one.scrollTop)
  // The list can glide after the finger lifts. Listen before the stroke so even an immediate stop is recorded.
  await high.evaluate((one) => one.addEventListener('scrollend', () => one.classList.add('scrolled'), { once: true }))
  await finger.down(x + 700, y + 180)
  await finger.to(x + 690, y + 60)
  await finger.to(x + 100, y + 50)
  assert.equal(await moved(page), -2560)
  await finger.up()
  await water(page).locator('.high.scrolled').waitFor()
  const was = await scrolled()
  assert.ok(was > 50, `the list went ${was}`)
  // The same list, sideways.
  await stroke(page, finger, [x + 100, y + 100], [1200, 80], async () => assert.equal(await moved(page), -2560 + 1200))
  assert.equal(await scrolled(), was)
  assert.equal(await current(page), 0)
}))

test('what goes sideways itself keeps its swipe', () => on([WATER], async (page, finger) => {
  await dots(page).nth(1).tap()
  await water(page).getByText('water 3').waitFor()
  const wide = water(page).locator('.wide')
  const { x, y } = (await wide.boundingBox())!
  await stroke(page, finger, [x + 500, y + 30], [-300, 5])
  assert.ok((await wide.evaluate((one) => one.scrollLeft)) > 200)
  await stroke(page, finger, [x + 20, y + 30], [1200, 5])
  await stroke(page, finger, [x + 20, y + 30], [1200, 5], async () => assert.equal(await moved(page), -2560, 'also where it is at its end'))
  const own = (await water(page).locator('.own').boundingBox())!
  await stroke(page, finger, [own.x + 20, own.y + 30], [1200, 5], async () => assert.equal(await moved(page), -2560))
  assert.equal(await current(page), 1)
}))

test('a second finger, or a row that news takes away under the finger, leaves no page half way', () => on([WATER], async (page, finger) => {
  await finger.down(2000, 400)
  await finger.to(1500, 400)
  assert.equal(await moved(page), -500)
  await finger.session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: 1500, y: 400, id: 0 }, { x: 900, y: 300, id: 1 }] })
  await page.waitForTimeout(100)
  assert.equal(await moved(page), 0)
  await finger.session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  await dots(page).nth(1).tap()
  await water(page).getByText('water 3').waitFor()
  const { x, y } = (await water(page).locator('.gone').boundingBox())!
  await stroke(page, finger, [x + 20, y + 10], [1200, 0], async () => {
    assert.equal(await water(page).locator('.gone').count(), 0)
    assert.equal(await moved(page), -2560 + 1200)
  })
  assert.equal(await moved(page), 0)
}))

test('the dots lead there by mouse, and the mouse takes no page along', () => on([WATER, WIND], async (page) => {
  for (const n of [2, 1, 0, 1]) {
    await dots(page).nth(n).click()
    assert.equal(await current(page), n)
    assert.equal(await moved(page), n && -2560 * n)
  }
  await page.mouse.move(2000, 650)
  await page.mouse.down()
  await page.mouse.move(400, 650, { steps: 6 })
  await page.mouse.up()
  assert.equal(await current(page), 1)
  // They stand below the cards, and what they take of a finger's place is less than the space there and the edge of a card.
  for (const box of await dots(page).evaluateAll((all) => all.map((one) => one.getBoundingClientRect().toJSON()))) assert.deepEqual([box.bottom, box.height, box.width], [720, 24, 44])
}, EDGE))

test('a board without further pages is as before, without dots', () => on([], async (page, finger) => {
  assert.equal(await dots(page).count(), 0)
  await stroke(page, finger, [2000, 400], [-1200, 0], async () => assert.equal(await moved(page), 0))
  assert.equal(await page.locator('.row-of').evaluate((one) => getComputedStyle(one).translate), 'none')
}))

test('a page that nobody sees asks for nothing, and shows what it last had at once', () => on([WATER], async (page, finger) => {
  const seldom = async () => {
    await page.waitForTimeout(1200)
    asked = []
    await page.waitForTimeout(2500)
    return [...new Set(asked)].sort()
  }
  level = 3
  await page.getByText('card 3').waitFor()
  assert.deepEqual(await seldom(), ['card'])
  assert.equal(await water(page).locator('output').textContent(), '', 'nothing was asked for it yet')
  await dots(page).nth(1).tap()
  await water(page).getByText('water 3').waitFor()
  assert.deepEqual(await seldom(), ['water'])
  await dots(page).nth(0).tap()
  level = 4
  await page.getByText('card 4').waitFor()
  // What it asks once waits as well.
  await page.evaluate(() => void (window as unknown as { once: () => void }).once())
  assert.deepEqual(await seldom(), ['card'])
  // A finger that only begins to draw it in sees what it last had, and then what is now.
  await finger.down(2000, 400)
  await finger.to(1700, 400)
  assert.ok(/^water [34]$/.test((await water(page).locator('output').textContent())!))
  await water(page).getByText('water 4').waitFor()
  await page.waitForFunction(() => (window as unknown as { answered?: number }).answered === 4)
  await page.waitForTimeout(150)
  await finger.up()
  assert.deepEqual(await seldom(), ['card'], 'it was let go, and asks no more')
  assert.equal(await page.evaluate(() => (window as unknown as { drawn: number }).drawn), 1, 'it is drawn once')
  level = 3
}))

test('what is chosen on a page stays with it, also when the board is opened another day', () => on([WATER, WIND], async (page, finger, id) => {
  await dots(page).nth(1).tap()
  await water(page).getByRole('button', { name: 'Quay' }).tap()
  await water(page).getByText('{"at":"quay"}').waitFor()
  assert.match(page.url(), /plugin\/pier\/water\?at=quay$/)
  await dots(page).nth(2).tap()
  assert.match(page.url(), /plugin\/pier\/wind$/)
  assert.equal(await water(page).locator('.words').textContent(), '{"at":"quay"}')
  const other = await page.context().newPage()
  await other.goto(`${site.url}?app=1#/board/${id}`)
  await dots(other).nth(1).tap()
  await water(other).getByText('{"at":"quay"}').waitFor()
  await other.close()
  // One that is not seen changes its own words and nobody else's.
  await page.evaluate(() => (window as unknown as { later: () => void }).later())
  await water(page).getByText('{"at":"later"}').waitFor()
  assert.match(page.url(), /plugin\/pier\/wind$/)
  await dots(page).nth(1).tap()
  // Its own address is that of the page on the board.
  await water(page).getByRole('link', { name: 'Itself' }).tap()
  await water(page).getByText('{"at":"here"}').waitFor()
  assert.match(page.url(), new RegExp(`#/board/${id}/plugin/pier/water\\?at=here$`))
}))

test('details open on the page and close as on the cards, also by turning', () => on([WATER], async (page, finger) => {
  await dots(page).nth(1).tap()
  const mark = water(page).getByRole('link', { name: 'A mark' })
  const panel = page.locator('.panel')
  await mark.tap()
  await panel.getByText('The mark itself').waitFor()
  assert.equal(await current(page), 1)
  await page.getByRole('button', { name: 'One step out' }).tap()
  await panel.waitFor({ state: 'detached' })
  await mark.tap()
  await panel.waitFor()
  await bring(page)
  await panel.waitFor({ state: 'detached' })
  assert.ok((await bar(page)) > 0)
  await page.touchscreen.tap(1000, 690)
  await mark.tap()
  await panel.waitFor()
  await stroke(page, finger, [200, 690], [1200, 0])
  await panel.waitFor({ state: 'detached' })
  assert.equal(await current(page), 0)
  await stroke(page, finger, [2000, 400], [-1200, 0])
  assert.equal(await panel.count(), 0, 'one comes back to the page, and not to what was open')
  // The browser's way back goes through the pages as well.
  await page.goBack()
  assert.equal(await current(page), 0)
}))

test('from a pill on the cards one comes back to the cards, and the page is still there', () => on([WATER], async (page) => {
  await page.locator('.tile a.pill').first().tap()
  await page.getByRole('link', { name: 'Go back', exact: true }).tap()
  await page.locator('.crew .entry').first().waitFor()
  assert.equal(await current(page), 0)
  assert.equal(await dots(page).count(), 2)
}))

test('Arrange chooses the pages and their order by finger, and turns none', () => on([], async (page, finger, id) => {
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  const kept = async () => (await (await page.request.get(`${site.url}api/boards`)).json()).boards.find((one: { id: string }) => one.id === id).pages
  await bring(page)
  await button('Arrange').tap()
  await button('Pages').tap()
  const list = page.locator('#pages')
  assert.deepEqual((await list.locator('.row').allTextContents()).map((text) => text.trim()), ['Add Calls about', 'Add Water', 'Add Wind'])
  await button('Add Wind').tap()
  await button('Add Water').tap()
  assert.deepEqual(await list.locator('.page .cut').allTextContents(), ['Wind', 'Water'])
  for (const one of await list.locator('button').all()) {
    const { width, height } = (await one.boundingBox())!
    assert.ok(width >= 44 && height >= 44, `${width} by ${height}`)
  }
  await button('Water sooner').tap()
  assert.deepEqual(await list.locator('.page .cut').allTextContents(), ['Water', 'Wind'])
  assert.ok(await button('Water sooner').isDisabled())
  await page.touchscreen.tap(200, 600)
  assert.equal(await dots(page).count(), 0)
  await stroke(page, finger, [2000, 400], [-1200, 0], async () => assert.equal(await moved(page), 0))
  // A card goes along with the finger.
  const handle = (await page.getByRole('button', { name: 'Move Agents', exact: true }).boundingBox())!
  await finger.down(handle.x + 20, handle.y + 20)
  await finger.to(handle.x + 320, handle.y + 20)
  assert.equal(await page.locator('.held').count(), 1)
  await finger.to(handle.x + 20, handle.y + 20)
  // It is put down and not thrown: for a moment after that a browser takes no tap.
  await page.waitForTimeout(150)
  await finger.up()
  assert.equal(await kept(), undefined)
  await button('Done').tap()
  await dots(page).first().waitFor()
  assert.deepEqual(await kept(), [WATER, WIND])
  // Arrange is about the cards, so from a page one comes to them.
  await dots(page).nth(2).tap()
  assert.equal(await current(page), 2)
  await bring(page)
  await button('Arrange').tap()
  await button('Pages').tap()
  assert.equal(await moved(page), 0)
  await button('Take off Water').tap()
  await page.touchscreen.tap(200, 600)
  // Leaving asks first, as for a card that was moved.
  await page.keyboard.press('Escape')
  await page.getByRole('dialog').waitFor()
  await page.keyboard.press('Escape')
  await button('Done').tap()
  await dots(page).first().waitFor()
  assert.deepEqual(await kept(), [WIND])
  assert.equal(await dots(page).count(), 2)
}))

test('a page whose plugin is gone says so in its place, and can be taken off', () => on(['plugin:wreck/hull', WATER], async (page, finger, id) => {
  await stroke(page, finger, [2000, 400], [-1200, 0])
  await page.locator('[data-page="plugin:wreck/hull"]').getByText("The plugin wreck is not in Praetorium's folder for plugins.").waitFor()
  await stroke(page, finger, [2000, 400], [-1200, 0])
  await water(page).getByText('water 3').waitFor()
  await bring(page)
  await page.getByRole('button', { name: 'Arrange', exact: true }).tap()
  await page.getByRole('button', { name: 'Pages', exact: true }).tap()
  await page.getByRole('button', { name: 'Take off wreck, hull' }).tap()
  await page.touchscreen.tap(200, 600)
  await page.getByRole('button', { name: 'Done', exact: true }).tap()
  await dots(page).first().waitFor()
  assert.equal(await dots(page).count(), 2)
}))

for (const [name, options, address] of [
  ['a phone', { viewport: { width: 390, height: 844 }, isMobile: true }, (id: string) => `#/board/${id}`],
  ['a phone on its side', { viewport: { width: 844, height: 390 }, isMobile: true }, (id: string) => `#/board/${id}`],
  ['a widget', { viewport: { width: 1688, height: 696 } }, (id: string) => `#/widget/${id}`],
  ['an ordinary window', { viewport: { width: 1600, height: 900 } }, (id: string) => `#/board/${id}`],
] as [string, BrowserContextOptions, (id: string) => string][])
  test(`one swipes on ${name} as well`, () => on([WATER], async (page, finger) => {
    const { x, y, width, height } = (await page.locator('.pages').boundingBox())!
    await stroke(page, finger, [x + width * 0.8, y + height / 2], [-width * 0.6, 10])
    assert.equal(await current(page), 1)
    const place = (await water(page).boundingBox())!
    assert.deepEqual([place.x, place.width].map(Math.round), [x, width].map(Math.round))
    await water(page).getByText('water 3').waitFor()
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
    await stroke(page, finger, [x + width * 0.2, y + height * 0.9], [width * 0.6, 10])
    assert.equal(await current(page), 0)
    // On a phone the cards scroll below each other, and go on doing so.
    if (width < 400) {
      const room = page.locator('.room.scrolls')
      await stroke(page, finger, [x + width / 2, y + height * 0.8], [20, -300])
      assert.ok((await room.evaluate((one) => one.scrollTop)) > 100)
      assert.equal(await current(page), 0)
    }
  }, options, address))

test('a page fills the window, also where the cards are drawn smaller for the screen they are laid out for', () => on([WATER], async (page, finger, id) => {
  const { boards } = await (await page.request.get(`${site.url}api/boards`)).json()
  const was = boards.find((one: { id: string }) => one.id === id)
  assert.ok((await page.request.post(`${site.url}api/boards/change`, { data: { was, board: { ...was, screen: { name: 'Corsair Xeneon Edge', width: 2560, height: 720 } } } })).ok())
  await page.locator('.room.drawn').first().waitFor()
  await stroke(page, finger, [900, 200], [-700, 0])
  assert.equal(await current(page), 1)
  assert.ok((await page.locator('.room.drawn').evaluate((one) => one.getBoundingClientRect().width / (one as HTMLElement).offsetWidth)) < 0.51)
  assert.deepEqual(await water(page).locator('.plugin').boundingBox(), { x: 12, y: 12, width: 1256, height: 696 })
}, { viewport: { width: 1280, height: 720 } }))

test('the example of the documentation has its page beside the cards', () => on(['plugin:example/calls'], async (page, finger) => {
  await stroke(page, finger, [2000, 400], [-1200, 0])
  const own = page.locator('[data-page="plugin:example/calls"]')
  await own.locator('.example-list a').first().waitFor()
  for (const what of ['.example-list a', '.field']) assert.ok((await own.locator(what).first().boundingBox())!.height >= 44, what)
  await own.locator('.example-list a').first().tap()
  await page.locator('.panel .inner h1').waitFor()
  await page.getByRole('button', { name: 'One step out' }).tap()
  await own.getByPlaceholder('A word').fill('ferry')
  await page.waitForURL(/plugin\/example\/calls\?word=ferry$/)
}))
