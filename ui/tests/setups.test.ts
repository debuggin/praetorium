import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { officina, type Officina } from './officina.ts'

let site: Officina
before(async () => (site = await officina()))
after(() => site?.stop())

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
  const card = page.locator('section.card').filter({ hasText: 'Who loads this machine' })
  await card.getByText('1 program', { exact: true }).waitFor()
  assert.equal(await card.locator('a.share, button.copy').count(), 0)
  assert.match(await card.innerText(), /No record for agent fedcba98/)
})
