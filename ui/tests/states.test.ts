// The five states of a task, each with the same word wherever it stands, and what was saved when there were four.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

/** How many there are of each. No two are the same, so that no word can stand at the number of another. */
const COUNTS = { Assigned: 1, Ready: 5, Blocked: 2, Finished: 4, Closed: 3 }
const ALL = 15

/** An epic, which is in no column, and tasks in every state. */
async function tasks(page: Page) {
  await page.route('**/api/tasks*', async (route) => {
    const answer = await (await route.fetch()).json()
    const like = { ...answer.items.find((item: { id: string }) => item.id === 'p-b0ard'), place: null, waits: [], needs: [], states: [] }
    const some = (n: number, name: string, more: object) => Array.from({ length: n }, (_, k) => ({ ...like, id: `p-${name}${k}`, title: `Made up ${name} ${k}`, ...more }))
    const items = [
      ...some(1, 'epic', { kind: 'epic', state: 'open' }), ...some(1, 'assi', { state: 'claimed' }), ...some(5, 'read', { state: 'open' }),
      ...some(2, 'bloc', { state: 'open', waits: ['p-read0'], needs: ['p-read0'] }), ...some(4, 'fini', { state: 'completed' }), ...some(3, 'clos', { state: 'closed' }),
    ]
    await route.fulfill({ json: { ...answer, items } })
  })
}
async function on(size: { width: number; height: number }, address: string, look: (page: Page) => Promise<void>) {
  const context = await site.browser.newContext({ reducedMotion: 'reduce', viewport: size })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  try {
    await tasks(page)
    await page.goto(site.url + address)
    await look(page)
  } finally {
    // A refresh can still be reading the tasks response, which belongs to this context.
    await page.unrouteAll({ behavior: 'wait' })
    await context.close()
  }
}
const WIDE = { width: 1920, height: 1080 }
const TASKS = '#/tasks?project=all'

/** What the pills say, and what the columns hold. */
const pills = (page: Page) => page.locator('.states button').evaluateAll((all) => Object.fromEntries(all.map((one) => [one.querySelector('.name')!.textContent, Number(one.querySelector('b')!.textContent)])))
const columns = (page: Page) => page.locator('.board .column').evaluateAll((all) => Object.fromEntries(all.map((one) => [one.querySelector('h2 .cut')!.textContent, one.querySelectorAll('.task').length])))
const without = (...names: (keyof typeof COUNTS)[]) => Object.fromEntries(Object.entries(COUNTS).filter(([name]) => !names.includes(name as keyof typeof COUNTS)))
async function shows(page: Page, wanted: object) {
  await page.waitForFunction((count) => document.querySelectorAll('.board .column').length === count, Object.keys(wanted).length)
  assert.deepEqual(await columns(page), wanted)
}

test('each state has a pill and a column of its own, and together they are all tasks', () =>
  on(WIDE, TASKS, async (page) => {
    await shows(page, COUNTS)
    assert.deepEqual(await pills(page), COUNTS)
    assert.equal(Object.values(COUNTS).reduce((a, b) => a + b), ALL)
    assert.deepEqual(Object.keys(await pills(page)), Object.keys(COUNTS), 'in the order in which a task goes through them')
  }))

test('Closed is switched off and on, and leaves Finished alone', () =>
  on(WIDE, TASKS, async (page) => {
    const pill = page.locator('.states').getByRole('button', { name: /^Closed/ })
    await pill.click()
    await shows(page, without('Closed'))
    assert.equal(await pill.getAttribute('aria-pressed'), 'false')
    assert.deepEqual(await pills(page), COUNTS, 'a pill that is off still says how many there are')
    await page.reload()
    await shows(page, without('Closed'))
    await pill.click()
    await shows(page, COUNTS)
    await page.locator('.states').getByRole('button', { name: /^Finished/ }).click()
    await shows(page, without('Finished'))
  }))

test('an address from when closed tasks stood among the finished ones still hides both, and each comes back alone', () =>
  on(WIDE, `${TASKS}&hide=waiting,completed`, async (page) => {
    await shows(page, without('Blocked', 'Finished', 'Closed'))
    await page.locator('.states').getByRole('button', { name: /^Closed/ }).click()
    await shows(page, without('Blocked', 'Finished'))
    await page.locator('.states').getByRole('button', { name: /^Finished/ }).click()
    await shows(page, without('Blocked'))
  }))

test('a card that was pinned then shows the same tasks, and is called by the words of now', () =>
  on(WIDE, '#/board', async (page) => {
    const cards = [{ source: 'list:tasks?project=all&hide=claimed,waiting,completed', x: 0, y: 0, w: 6, h: 12 }, { source: 'task:p-bloc1', x: 6, y: 0, w: 6, h: 12 }]
    assert.ok((await page.request.post(`${site.url}api/boards/change`, { data: { board: { id: '57a7e', name: 'Quay', cards } } })).ok())
    await page.goto(`${site.url}#/board/57a7e`)
    const [list, task] = [page.locator('.stand').first(), page.locator('.stand').last()]
    await list.getByRole('link', { name: 'All 5', exact: true }).waitFor()
    assert.equal(await list.locator('.task').count(), 5)
    await list.getByText('Hide Assigned, Blocked, Finished, Closed').waitFor()
    await task.getByText('Blocked by p-read0', { exact: true }).waitFor()
    assert.match(await task.innerText(), /harbour · Blocked$/m)
  }))

for (const [name, size] of Object.entries({ 'a wide page': WIDE, 'a second screen': { width: 2560, height: 720 }, 'a phone': { width: 390, height: 844 } }))
  test(`Start says in its headings how it is ordered, on ${name}`, () =>
    on(size, '#/start', async (page) => {
      for (const heading of ['Active now, ordered by time idle', 'Starting next, ordered by priority', 'Assigned, ordered by time idle'])
        await page.locator('h2', { hasText: heading }).waitFor()
    }))

test('what a task is blocked by and what it blocks have these words in its details', () =>
  on(WIDE, `${TASKS}&way=task:p-8wq2r`, async (page) => {
    await page.unrouteAll({ behavior: 'wait' })
    await page.reload()
    const headings = page.locator('.panel h2')
    await headings.filter({ hasText: /^Blocked by/ }).or(headings.filter({ hasText: /^Blocks/ })).first().waitFor()
    assert.doesNotMatch(await page.locator('main').innerText(), /waits for p-|Makes possible|Has it now/i)
  }))
