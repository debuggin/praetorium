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

test('docked touch rows adjoin and take a tap right up to either edge', async () => {
  const { page, go, wrong, close } = await still(browser, dist, { viewport: { width: 2560, height: 720 }, hasTouch: true }, 'dark')
  try {
    await page.route('**/api/boards*', (route) => route.fulfill({ json: { boards: [] } }))
    await go('#/tasks?project=all&board=card/next')
    const rows = page.locator('aside.scroll .line').first().locator('.part')
    const [a, b] = await rows.evaluateAll((all) => all.map((row) => row.getBoundingClientRect().toJSON()))
    assert.equal(a.height, 38)
    assert.equal(a.bottom, b.top)
    await page.touchscreen.tap(b.x + 30, b.top + 1)
    assert.equal(await rows.last().getAttribute('aria-pressed'), 'true')
    await page.touchscreen.tap(a.x + 130, a.bottom - 1)
    assert.equal(await rows.first().getAttribute('aria-pressed'), 'true')
    assert.deepEqual(wrong, [])
  } finally {
    await close()
  }
})

test('the docked list keeps long names on one line with the count and shows them whole on hover and focus', async () => {
  const { page, go, wrong, close } = await still(browser, dist, {}, 'dark')
  try {
    await go(STILL['tasks, board'])
    const side = page.locator('aside.scroll')
    const button = side.locator('.part').filter({ has: page.locator('.push') }).first()
    const label = button.locator('.lines')
    const long = 'Evening crossings to the island when the usual pier is closed for repairs'
    const height = await button.evaluate((row) => row.clientHeight)
    await label.evaluate((name, text) => { name.textContent = text }, long)
    assert.equal(await button.evaluate((row) => row.clientHeight), height)
    assert.ok(await side.evaluate((list) => list.offsetWidth > 232 && list.clientWidth === list.scrollWidth))
    assert.ok(await label.evaluate((name) => name.scrollWidth > name.clientWidth && getComputedStyle(name).textOverflow === 'ellipsis'))
    assert.ok(await button.locator('.push').evaluate((count) => count.scrollWidth === count.clientWidth))
    const tip = page.getByRole('tooltip')
    await label.hover()
    assert.equal(await tip.innerText({ timeout: 3000 }), long)
    await page.mouse.move(0, 0)
    await tip.waitFor({ state: 'hidden' })
    await side.locator('.part').nth(1).focus()
    await page.keyboard.press('Tab')
    assert.equal(await tip.innerText({ timeout: 3000 }), long)
    await side.evaluate((list) => { list.style.width = '350px' })
    assert.equal(await side.evaluate((list) => list.offsetWidth), 350)
    assert.deepEqual(wrong, [])
  } finally {
    await close()
  }
})
