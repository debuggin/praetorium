import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

test('the first reading shows up before the count and clears when it finishes', async (t) => {
  const page = await site.browser.newPage({ viewport: { width: 360, height: 740 } })
  t.after(() => page.close())
  const state = await (await page.request.get(site.url + 'api/state')).json()
  let reading = { first: true, done: 0, total: 0 }
  await page.route('**/api/state', (route) => route.fulfill({ json: { ...state, reading, ready: reading.first ? 0 : 1 } }))
  await page.goto(site.url)
  const note = page.locator('p.note').filter({ hasText: 'a few minutes' })
  await note.waitFor()
  reading = { first: true, done: 2, total: 9 }
  await note.getByText('2 of 9').waitFor()
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 360)
  reading = { first: false, done: 9, total: 0 }
  await note.waitFor({ state: 'hidden' })
})

test('an unavailable tool and a damaged record are both explained', async (t) => {
  const page = await site.open('#/agents')
  t.after(() => page.close())
  const state = await (await page.request.get(site.url + 'api/state')).json()
  await page.route('**/api/state', (route) => route.fulfill({ json: { ...state, wrong: ['broken.db could not be read'] } }))
  await page.route('**/api/tasks', (route) => route.fulfill({
    json: { ready: true, away: 'No address of pensum is known.', since: Date.now(), projects: [], held_by_all: {}, items: [], unread: 0 },
  }))
  await page.reload()
  const warning = page.locator('details.note')
  await warning.locator('summary').filter({ hasText: 'pensum' }).click()
  assert.match(await warning.innerText(), /broken\.db/)
  assert.match(await warning.innerText(), /No address of pensum/)
})

test('a program can name an agent whose records are absent', async (t) => {
  const page = await site.open('#/agents')
  t.after(() => page.close())
  const load = await (await page.request.get(site.url + 'api/load')).json()
  const share = { agent: 'fedcba98-0000-4000-8000-000000000001', about: null, cpu: 1, memory: 1024, gpu: 0, programs: 1, most: null }
  await page.route('**/api/load', (route) => route.fulfill({ json: { ...load, at: Date.now(), agents: [share] } }))
  await page.goto(site.url + '#/usage')
  const card = page.locator('section.card').filter({ hasText: 'Agent utilisation' })
  await card.getByText('1 program', { exact: true }).waitFor()
  assert.equal(await card.locator('a.share, button.copy').count(), 0)
  assert.match(await card.innerText(), /No record for agent fedcba98/)
})

test('on a phone both warnings fit, and what they say opens over the whole width', async () => {
  const context = await site.browser.newContext({ viewport: { width: 360, height: 740 }, isMobile: true, hasTouch: true })
  try {
    const page = await context.newPage()
    await page.route('**/api/state', async (route) => route.fulfill({ json: { ...(await (await route.fetch()).json()), wrong: Array.from({ length: 12 }, (_, n) => `R:/harbour/records/northern-pier/${n}/broken.db could not be read: it is damaged`) } }))
    const away = (rest: object) => ({ ready: true, away: 'No address of it is known.', since: Date.now(), ...rest })
    await page.route('**/api/tasks', (route) => route.fulfill({ json: away({ projects: [], held_by_all: {}, items: [], unread: 0 }) }))
    await page.route('**/api/memories', (route) => route.fulfill({ json: away({ all: [], links: {} }) }))
    await page.goto(site.url + '#/agents')
    const summary = page.locator('details.note summary')
    await summary.filter({ hasText: /(pensum, tabula|tabula, pensum) unavailable/ }).tap()
    const inside = async (what: typeof summary) => {
      const box = (await what.boundingBox())!
      assert.ok(box.x >= 0 && box.x + box.width <= 360, JSON.stringify(box))
      return box
    }
    assert.ok((await inside(summary)).height >= 44)
    assert.ok((await inside(page.locator('details.note .card'))).width > 330)
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 360)
  } finally {
    await context.close()
  }
})
