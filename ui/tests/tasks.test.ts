import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser } from 'playwright-core'
import { wholeOf } from './many.ts'
import { pagesNow } from './pages.ts'
import { items, still, STILL } from './still.ts'

let browser: Browser
let dist: string
before(async () => {
  dist = await pagesNow('tasks')
  browser = await chromium.launch({ channel: 'chrome', headless: true })
})
after(() => browser?.close())

test('a copied holds: list leaves one row per child and the rest of the epic intact', async () => {
  const { page, go, wrong, close } = await still(browser, dist, {}, 'dark')
  try {
    const epic = wholeOf(items, items.find((item) => item.kind === 'epic')!.id)
    // The copied list comes first. The newest child is not in the task index yet.
    const child = { ...epic.holds[0], id: 'p-quays', title: 'Light the quay' }
    const holds = [{ ...child, title: 'Old name' }, ...epic.holds, child]
    await page.route('**/api/task/*', (route) => route.fulfill({ json: { ...epic, holds, history: [{ at: '2026-03-14 08:00Z', who: 'Harbour', text: 'created' }] } }))
    await go(STILL['an epic'])
    assert.deepEqual(wrong, [])
    const panel = page.locator('.panel')
    assert.equal(await panel.getByText(epic.texts[0].text).count(), 1)
    assert.equal(await panel.getByText(`Holds ${epic.holds.length + 1} items`).count(), 1)
    assert.equal(await panel.locator('.task').count(), epic.holds.length + 1)
    assert.equal(await panel.getByText(child.title, { exact: true }).count(), 1)
    assert.equal(await panel.getByText(/History 1/).count(), 1)
  } finally {
    await close()
  }
})

test('a heading repeated in the text leaves both passages readable', async () => {
  const { page, go, wrong, close } = await still(browser, dist, {}, 'dark')
  try {
    const task = wholeOf(items, items.find((item) => item.state === 'claimed')!.id)
    const texts = ['First passage', 'Second passage'].map((text) => ({ name: 'description', text }))
    await page.route('**/api/task/*', (route) => route.fulfill({ json: { ...task, texts } }))
    await go(STILL['a task'])
    assert.deepEqual(wrong, [])
    for (const { text } of texts) assert.equal(await page.locator('.panel').getByText(text).count(), 1)
  } finally {
    await close()
  }
})

test('an agent names both tasks and only counts two or more left over', async () => {
  const { page, go, wrong, close } = await still(browser, dist, {}, 'dark')
  try {
    const claimed = items.filter((item) => item.state === 'claimed')
    const tasks = ['Paint', 'Sweep', 'Mend', 'Light', 'Open'].map((title, n) => ({
      ...claimed[n], title, holder: claimed[n < 2 ? 0 : 1].holder,
    }))
    await page.route('**/api/tasks*', (route) => route.fulfill({ json: { ready: true, projects: ['harbour'], items: tasks, held_by_all: {}, unread: 0 } }))
    await go(STILL.agents)
    const names = tasks.map((item) => `${item.id} ${item.title}`)
    const row = (n: number) => page.locator('.agent .lines.small').filter({ hasText: names[n] })
    assert.equal(await row(0).innerText(), names.slice(0, 2).join(', '))
    assert.equal(await row(2).innerText(), `${names[2]}, and 2 more`)
    assert.equal(await row(2).getAttribute('data-tip'), names.slice(2).join('\n'))
    assert.deepEqual(wrong, [])
  } finally {
    await close()
  }
})
