// The two numbers of the card Today lead to the tasks that they count, wherever the card stands.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => {
  site = await praetorium()
  const board = { id: '70da7', name: 'Quay', cards: null }
  const made = await fetch(`${site.url}api/boards/change`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ board }) })
  assert.ok(made.ok)
})
after(() => site?.stop())

/** Where it is noon now, so that the hours before belong to today whenever the tests run. */
const ahead = 12 - new Date().getUTCHours()
const timezoneId = `Etc/GMT${ahead > 0 ? '-' : '+'}${Math.abs(ahead)}`
const HOUR = 3_600_000
const counts = { finished: 3, opened: 4 }

/** Beside what the harbour has: tasks that are easily counted wrong. */
async function tasks(page: Page) {
  const now = Date.now()
  const long = now - 90 * HOUR
  await page.route('**/api/tasks*', async (route) => {
    const answer = await (await route.fetch()).json()
    const like = { ...answer.items.find((item: { id: string }) => item.id === 'p-b0ard'), waits: [], place: null }
    const one = (id: string, state: string, created: number, states: [number, string][] = [], kind = 'task') => ({ ...like, id, kind, state, created, states, title: `Made up ${id}` })
    const items = [
      one('p-0nce1', 'completed', long, [[now - 3 * HOUR, 'completed']]),
      one('p-tw1ce', 'completed', long, [[now - 4 * HOUR, 'completed'], [now - 3 * HOUR, 'open'], [now - 2 * HOUR, 'completed']]),
      one('p-n3wd0', 'completed', now - 5 * HOUR, [[now - HOUR, 'completed']], 'bug'),
      one('p-dr0pp', 'closed', long, [[now - HOUR, 'closed']]),
      one('p-aga1n', 'open', long, [[now - 4 * HOUR, 'completed'], [now - 3 * HOUR, 'open']]),
      one('p-bef0r', 'completed', long, [[now - 40 * HOUR, 'completed']]),
      one('p-ep1c1', 'completed', now - 2 * HOUR, [[now - HOUR, 'completed']], 'epic'),
      one('p-0pen1', 'open', now - 2 * HOUR), one('p-cla1m', 'claimed', now - 1.5 * HOUR, [[now - HOUR / 2, 'claimed']]), one('p-wa1ts', 'open', now - HOUR),
    ]
    items.at(-1).waits = ['p-0pen1']
    await route.fulfill({ json: { ...answer, items } })
  })
}

/** In the order of the page, the last one first. */
const list = async (page: Page) => page.locator('.column .task').evaluateAll((rows) => rows.map((row) => row.getAttribute('data-in')!.slice(5)))
const wanted = { finished: ['p-n3wd0', 'p-tw1ce', 'p-0nce1'], opened: ['p-wa1ts', 'p-cla1m', 'p-0pen1', 'p-n3wd0'] }

const places = [
  { name: "a board's own window", at: '?app=1#/board/70da7', width: 2560, height: 720, beside: true },
  { name: 'the page', at: '#/board/70da7', width: 1920, height: 1080, beside: true },
  { name: 'a widget', at: '#/card/today', width: 840, height: 344, beside: false },
  { name: 'a phone', at: '#/board/70da7', width: 390, height: 844, beside: false },
]
for (const { name, at, width, height, beside } of places)
  test(`${name}: a tap on finished or opened shows as many tasks as the number says, and one comes back`, async () => {
    const context = await site.browser.newContext({ hasTouch: true, reducedMotion: 'reduce', timezoneId, viewport: { width, height } })
    const page = await context.newPage()
    page.setDefaultTimeout(8000)
    try {
      await tasks(page)
      await page.goto(site.url + at)
      for (const what of ['finished', 'opened'] as const) {
        const link = page.getByRole('link', { name: `${counts[what]} ${what} today, in Tasks`, exact: true })
        assert.equal(await link.locator('.number').innerText(), String(counts[what]))
        await link.scrollIntoViewIfNeeded()
        // Where a finger may land: at the edges of 44 points it is still the link.
        const [high, hit] = await link.evaluate((one) => {
          const [box, area] = [one.getBoundingClientRect(), parseFloat(getComputedStyle(one, '::after').height)]
          return [area, one.contains(document.elementFromPoint(box.x + 4, box.y + area - 2))]
        })
        assert.ok(high >= 44 && hit, `${high} high`)
        await link.tap()
        await page.waitForURL(new RegExp(`today=${what}`))
        await page.locator('.column .task').first().waitFor()
        assert.deepEqual(await list(page), wanted[what])
        assert.equal(await page.getByText(`${counts[what]} items`, { exact: true }).count(), 1)
        const [left, below] = await page.locator('.column .task').evaluateAll(([first, second]) => {
          const [a, b] = [first, second].map((row) => row.getBoundingClientRect())
          return [b.left - a.left, b.top - a.top]
        })
        assert.ok(beside ? left > 400 && below === 0 : left === 0 && below > 20, 'two beside each other where there is room')
        assert.equal(await page.getByRole('heading', { name: `${what} today` }).count(), 1)
        // A task opens beside the list or over it, and where one still sees its row, a second tap lets go of it.
        const row = page.locator('.column .task').nth(1)
        await row.tap()
        await page.locator('.panel:not([inert]) .inner').waitFor()
        if (beside) await row.tap()
        else await page.locator('.panel').getByRole('button', { name: 'One step out' }).tap()
        await page.locator('.panel').waitFor({ state: 'detached' })
        assert.deepEqual(await list(page), wanted[what])
        // The address alone says it.
        await page.reload()
        await page.locator('.column .task').first().waitFor()
        assert.deepEqual(await list(page), wanted[what])
        const back = page.getByRole('link', { name: 'Go back', exact: true })
        if (await back.count()) await back.tap()
        else await page.goBack()
        await link.waitFor()
      }
    } finally {
      await context.close()
    }
  })

test('the numbers are reached by the keyboard, and the filter is switched off where the kinds are, and can be pinned', async () => {
  const context = await site.browser.newContext({ reducedMotion: 'reduce', timezoneId, viewport: { width: 1920, height: 1080 } })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  try {
    await tasks(page)
    await page.goto(site.url + '#/board')
    await page.getByRole('link', { name: '4 opened today, in Tasks', exact: true }).focus()
    await page.keyboard.press('Enter')
    await page.waitForURL(/today=opened/)
    const part = (name: RegExp) => page.locator('aside').getByRole('button', { name })
    assert.equal(await part(/^Opened\s*4$/).getAttribute('aria-pressed'), 'true')
    await part(/^Finished\s*3$/).click()
    await page.waitForURL(/today=finished/)
    assert.deepEqual(await list(page), wanted.finished)
    await part(/^Off\s*10$/).click()
    await page.waitForURL((url) => !url.hash.includes('today'))
    assert.equal(await page.locator('.column .task').count(), 9)
    // As a card it goes on showing the same tasks.
    const cards = [{ source: 'list:tasks?project=all&today=opened', x: 0, y: 0, w: 12, h: 12 }]
    assert.ok((await page.request.post(`${site.url}api/boards/change`, { data: { board: { id: '70da8', name: 'Pier', cards } } })).ok())
    await page.goto(site.url + '#/board/70da8')
    await page.getByRole('link', { name: 'All 4', exact: true }).waitFor()
    assert.equal(await page.locator('.stand .task').count(), 4)
  } finally {
    await context.close()
  }
})

for (const { name, at, width, height } of places.slice(0, 2))
  test(`${name}: the day and the kind are chosen each on its own, and each can be let go`, async () => {
    const context = await site.browser.newContext({ hasTouch: true, reducedMotion: 'reduce', timezoneId, viewport: { width, height } })
    const page = await context.newPage()
    page.setDefaultTimeout(8000)
    try {
      await tasks(page)
      await page.goto(site.url + at)
      await page.getByRole('link', { name: '3 finished today, in Tasks', exact: true }).tap()
      const part = (name: string) => page.locator('aside .part').filter({ has: page.getByText(name, { exact: true }) })
      /** What is marked in the two groups, how many each entry has, and how many tasks are seen. */
      const state = () => page.evaluate(() => {
        const [, kinds, days] = document.querySelectorAll('aside .line')
        const marked = (group: Element) => [...group.querySelectorAll('[aria-pressed=true] .lines')].map((one) => one.textContent)
        const counts = [kinds, days].map((group) => [...group.querySelectorAll('.push')].map((one) => one.textContent).join(' '))
        return [...marked(kinds), ...marked(days), ...counts, document.querySelectorAll('.column .task').length]
      })
      const shows = async (...wanted: (string | number)[]) => {
        for (let n = 0; n < 40 && String(await state()) !== String(wanted); n++) await page.waitForTimeout(50)
        assert.deepEqual(await state(), wanted)
      }
      // Of the ten made up here one is an epic, which the columns leave out, and one a bug.
      const [finished, ever] = ['3 2 1 0', '10 8 1 1']
      const [every, bugs] = ['10 3 4', '1 1 1']
      await page.locator('.column .task').first().waitFor()
      await shows('All kinds', 'Finished', finished, every, 3)
      await part('Bug').tap()
      await shows('Bug', 'Finished', finished, bugs, 1)
      await part('Finished').tap()
      await shows('Bug', 'Finished', finished, bugs, 1)
      await part('All kinds').tap()
      await shows('All kinds', 'Finished', finished, every, 3)
      await part('Off').tap()
      await shows('All kinds', 'Off', ever, every, 9)
      await part('Bug').tap()
      await shows('Bug', 'Off', ever, bugs, 1)
      await part('Opened').tap()
      await shows('Bug', 'Opened', '4 3 1 0', bugs, 1)
      // Each choice was a step.
      await page.goBack()
      await shows('Bug', 'Off', ever, bugs, 1)
      await page.goBack()
      await shows('All kinds', 'Off', ever, every, 9)
    } finally {
      await context.close()
    }
  })
