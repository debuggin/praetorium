// The addresses for a program that shows web pages as widgets: each card by itself, and a board without praetorium's bar,
// in a frame of another page and used by finger.
import assert from 'node:assert/strict'
import { appendFileSync } from 'node:fs'
import { createServer, type Server } from 'node:http'
import type { AddressInfo } from 'node:net'
import { after, before, test } from 'node:test'
import type { Frame, Page } from 'playwright-core'
import { known } from '../src/lib/screens.ts'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
let around: Server
let other: string
before(async () => {
  site = await praetorium()
  // Under another name of this machine, which for a browser is another site.
  around = createServer((asked, answer) => {
    const to = new URL(asked.url!, 'http://localhost').searchParams
    answer.setHeader('content-type', 'text/html')
    answer.end(`<!doctype html><body style="margin:0"><iframe allow="clipboard-write" src="${site.url}${to.get('to')}" style="display:block;border:0;width:100vw;height:100vh"></iframe>`)
  }).listen(0, '127.0.0.1')
  await new Promise((done) => around.once('listening', done))
  other = `http://localhost:${(around.address() as AddressInfo).port}/?to=`
})
after(async () => {
  around?.close()
  await site?.stop()
})

const sizes = known.filter(({ short }) => short).flatMap(({ across, upright }) => [across, upright])
const cards = {
  waiting: { title: 'Waiting for you', has: '.question' },
  agents: { title: 'Agents', has: '.entry' },
  next: { title: 'Next', has: '.task' },
  today: { title: 'Today', has: '.chart svg' },
  utilisation: { title: 'Utilisation', has: '.reading svg' },
  'agent-utilisation': { title: 'Agent utilisation', has: '.share' },
}
/** Where it is noon now: what the harbour finished two hours ago is then of today, also when the tests run just after midnight. */
const ahead = 12 - new Date().getUTCHours()
const timezoneId = `Etc/GMT${ahead > 0 ? '-' : '+'}${Math.abs(ahead)}`
async function widget(address: string) {
  const context = await site.browser.newContext({ hasTouch: true, reducedMotion: 'reduce', timezoneId, viewport: { width: 840, height: 344 } })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  const wrong: string[] = []
  page.on('pageerror', (e) => wrong.push(e.message))
  await page.goto(other + encodeURIComponent(address))
  const frame = (await (await page.locator('iframe').elementHandle())!.contentFrame())!
  return { context, page, frame, wrong }
}
const resize = async (page: Page, frame: Frame, [width, height]: [number, number]) => {
  await page.setViewportSize({ width, height })
  await frame.waitForFunction(([w, h]) => innerWidth === w && innerHeight === h, [width, height])
  await frame.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))
}
/** The outer edges of all cards together, and whether the page itself scrolls. */
const filled = (frame: Frame) => frame.evaluate(() => {
  const all = [...document.querySelectorAll('.tile .stand')].map((card) => card.getBoundingClientRect())
  const root = document.documentElement
  return { box: [Math.min(...all.map((b) => b.left)), Math.min(...all.map((b) => b.top)), Math.max(...all.map((b) => b.right)), Math.max(...all.map((b) => b.bottom))].map(Math.round), scrolls: root.scrollWidth > innerWidth || root.scrollHeight > innerHeight }
})

for (const [name, { title, has }] of Object.entries(cards))
  test(`#/card/${name} fills every widget by itself, and a thing opened there has a way back`, async () => {
    const { context, page, frame, wrong } = await widget(`#/card/${name}`)
    try {
      await frame.locator(has).first().waitFor()
      for (const size of sizes) {
        await resize(page, frame, size)
        assert.deepEqual(await filled(frame), { box: [0, 0, ...size], scrolls: false }, size.join(' by '))
        assert.equal(await frame.getByRole('heading', { name: title, exact: true }).count(), 1)
        assert.equal(await frame.locator('nav, .line, .pin').count(), 0, 'nothing of praetorium stands around it')
        // Its first part is in sight without scrolling.
        const seen = await frame.locator(has).first().evaluate((one) => {
          const [own, room] = [one.getBoundingClientRect(), one.closest('.content')!.getBoundingClientRect()]
          return own.top >= room.top - 1 && own.top < room.bottom - 20
        })
        assert.ok(seen, `${size.join(' by ')}: ${has} is seen`)
        if (name === 'today') {
          const [below, over] = await frame.locator('.content').evaluate((content) => {
            const chart = content.querySelector('.chart svg[role=img]')!.getBoundingClientRect()
            return [content.getBoundingClientRect().bottom - chart.bottom, content.scrollHeight - content.clientHeight]
          })
          assert.ok(below > -1 && below < 8 && over === 0, `${size.join(' by ')}: the graph ends ${below} above the lower edge of the card`)
        }
        // What the day opens is a list (tests/today), and the machine alone has nothing that opens.
        if (name === 'today' || name === 'utilisation') continue
        const row = frame.locator('.tile .hold a.row').first()
        await row.tap()
        await frame.locator('.panel .inner').waitFor()
        await frame.locator('.panel').getByRole('button', { name: 'One step out' }).tap()
        await frame.locator('.panel').waitFor({ state: 'detached' })
        await row.waitFor()
      }
      assert.deepEqual(wrong, [])
    } finally {
      await context.close()
    }
  })

test('a link out of a widget to another view leaves a way back to the card', async () => {
  const { context, page, frame, wrong } = await widget('#/card/agents')
  try {
    for (const size of [sizes[0], sizes[4]]) {
      await resize(page, frame, size)
      await frame.locator('.entry').filter({ hasText: 'Spring at the ticket office' }).tap()
      await frame.locator('.panel a').filter({ hasText: /calls$/ }).tap()
      await frame.waitForURL(/#\/history/)
      await frame.getByRole('link', { name: 'Go back', exact: true }).tap()
      await frame.waitForURL(/#\/card\/agents$/)
      await frame.locator('.entry').first().waitFor()
      assert.equal(await frame.locator('nav, .line').count(), 0)
    }
    assert.deepEqual(wrong, [])
  } finally {
    await context.close()
  }
})

test('what is copied in Boards opens as it is, and goes on doing so when the board has another name', async () => {
  const context = await site.browser.newContext({ hasTouch: true, reducedMotion: 'reduce', viewport: { width: 1280, height: 800 }, permissions: ['clipboard-read', 'clipboard-write'] })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  const board = { id: 'd1', name: 'Quay', cards: [{ source: 'crew', x: 0, y: 0, w: 6, h: 12 }, { source: 'day', x: 6, y: 0, w: 6, h: 12 }] }
  const save = async (data: object) => assert.ok((await page.request.post(`${site.url}api/boards/change`, { data })).ok())
  try {
    await save({ board })
    await page.goto(`${site.url}#/board/d1`)
    await page.locator('.crew .entry').first().waitFor()
    await page.getByRole('button', { name: 'Boards', exact: true }).tap()
    await page.getByRole('button', { name: 'Widget addresses', exact: true }).tap()
    const copied: string[] = []
    for (const name of ['Quay', ...Object.values(cards).map(({ title }) => title)]) {
      const button = page.getByRole('button', { name: `Copy widget address of ${name}`, exact: true })
      await button.tap()
      await button.getByText('Copied', { exact: true }).waitFor()
      copied.push(await page.evaluate(() => navigator.clipboard.readText()))
    }
    assert.deepEqual(copied, [`${site.url}#/widget/d1`, ...Object.keys(cards).map((name) => `${site.url}#/card/${name}`)])
    await save({ was: { ...board, shelf: [] }, board: { ...board, name: 'Long quay' } })
    const own = await context.newPage()
    await own.setViewportSize({ width: 1688, height: 696 })
    await own.goto(copied[0])
    await own.locator('.crew .entry').first().waitFor()
    assert.deepEqual(await filled(own.mainFrame()), { box: [0, 0, 1688, 696], scrolls: false })
    assert.equal(await own.locator('.line').count(), 0)
    for (const [n, { title }] of Object.values(cards).entries()) {
      await own.goto(copied[n + 1])
      await own.getByRole('heading', { name: title, exact: true }).waitFor()
      assert.equal(await own.locator('.tile').count(), 1)
    }
    await own.goto(`${site.url}#/card/weather`)
    await own.getByText('There is no card of this name.').waitFor()
    await own.getByRole('link', { name: 'Next', exact: true }).tap()
    await own.waitForURL(/#\/card\/next$/)
  } finally {
    await context.close()
  }
})

test('the command line of a board is copied with its id, and another device gets none', async () => {
  const context = await site.browser.newContext({ viewport: { width: 1280, height: 800 }, permissions: ['clipboard-read', 'clipboard-write'] })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  try {
    const board = { id: 'd2e4', name: 'North quay' }
    assert.ok((await page.request.post(`${site.url}api/boards/change`, { data: { board } })).ok())
    const { command } = await (await page.request.get(`${site.url}api/boards`)).json()
    assert.match(command, /harbour.* --data .*data'? board"? \{id\}$/)
    await page.goto(`${site.url}#/board/d2e4`)
    await page.getByRole('button', { name: 'Boards', exact: true }).click()
    const button = page.getByRole('button', { name: 'Copy command line of North quay', exact: true })
    await button.click()
    await button.getByText('Copied', { exact: true }).waitFor()
    assert.equal(await page.evaluate(() => navigator.clipboard.readText()), command.replace('{id}', 'd2e4'))
    // Another device isn't told of it.
    await page.route('**/api/boards?*', (route) => route.fulfill({ json: { version: 1, boards: [{ ...board, cards: null, shelf: [] }] } }))
    await page.route('**/api/boards', (route) => route.fulfill({ json: { version: 1, boards: [{ ...board, cards: null, shelf: [] }] } }))
    await page.reload()
    await page.getByRole('button', { name: 'Boards', exact: true }).click()
    await page.getByRole('dialog').getByRole('link', { name: 'North quay' }).waitFor()
    assert.equal(await button.count(), 0)
  } finally {
    await context.close()
  }
})

test('a card in a widget shows what happens now', async () => {
  const { context, page, frame } = await widget('#/card/waiting')
  try {
    await frame.locator('.question').waitFor()
    const { live } = await (await page.request.get(`${site.url}api/agents?live=true`)).json()
    const asks = live.find((one: { doing: { questions?: string[] }[] }) => one.doing.some((step) => step.questions))
    const id = asks.doing.find((step: { questions?: string[] }) => step.questions).id
    appendFileSync(asks.file, `${JSON.stringify({ type: 'user', timestamp: new Date().toISOString(), message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: id, content: 'Yes.' }] } })}\n`)
    await frame.locator('.question').waitFor({ state: 'detached' })
  } finally {
    await context.close()
  }
})

test('the tab is called Praetorium everywhere and has its icon', async (t) => {
  const page = await site.browser.newPage()
  t.after(() => page.close())
  for (const place of ['#/start', '#/usage', '#/board', '#/card/agents']) {
    await page.goto(site.url + place)
    await page.locator('#app > *').first().waitFor()
    assert.equal(await page.title(), 'Praetorium', place)
  }
  const icon = await page.request.get(new URL((await page.locator('link[rel=icon]').getAttribute('href'))!, site.url).href)
  assert.match(icon.headers()['content-type'], /svg/)
  assert.match(await icon.text(), /^<svg/)
})
