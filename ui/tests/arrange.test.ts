import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Locator, Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

function controls(page: Page, touch: boolean) {
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  async function reach(target: Locator) {
    await target.waitFor({ timeout: 5000 })
    for (let n = 0; n < 120; n++) {
      if (await target.evaluate((e) => document.activeElement === e)) return
      await page.keyboard.press('Tab')
    }
    assert.fail('Cannot tab to ' + target)
  }
  async function use(target: Locator) {
    if (touch) return target.tap({ timeout: 5000 })
    await reach(target)
    await page.keyboard.press('Enter')
  }
  const press = (name: string) => use(button(name))
  async function type(name: string) {
    const input = page.getByLabel('Board name')
    if (touch) await input.tap()
    else await reach(input)
    // The keyboard of a touch device commits text to the field that was tapped.
    await page.keyboard.insertText(name)
  }
  return { button, reach, use, press, type }
}

for (const touch of [true, false]) {
  const device = touch ? 'touch' : 'keyboard'
  test(`the board address survives a rename, sends to main and is removed once by ${device}`, async () => {
    const ctx = await site.browser.newContext({ hasTouch: touch, reducedMotion: 'reduce', viewport: { width: 2048, height: 576 } })
    const page = await ctx.newPage()
    const main = await ctx.newPage()
    const { use, press, type } = controls(page, touch)
    try {
      await page.goto(site.url + '#/start')
      await use(page.getByRole('link', { name: 'Boards' }))
      await press('Boards')
      await press('New board')
      await type('Deck')
      await press('Create board')
      await page.waitForURL(/#\/board\/[a-f0-9]+$/, { timeout: 5000 })
      const url = page.url()
      await page.locator('.waiting .blocked').waitFor()
      await press('Boards')
      await press('Rename')
      await type('Pier')
      await press('Save name')
      await page.getByRole('heading', { name: 'Pier', exact: true }).waitFor({ timeout: 5000 })
      assert.equal(page.url(), url)
      await page.reload()
      await page.getByRole('heading', { name: 'Pier', exact: true }).waitFor()
      assert.equal(await page.locator('.room .stand').count(), 5)
      await main.goto(site.url + '#/tasks')
      await main.locator('.column .task').first().waitFor()
      await press('Boards')
      await press('Open in main window Off')
      await press('Open in main window On')
      await press('Open in main window Off')
      await page.getByRole('button', { name: 'Open in main window On' }).waitFor()
      await press('Close boards')
      await use(page.locator('.waiting .blocked'))
      await main.waitForURL(/way=task:p-5tb8e/, { timeout: 5000 })
      assert.equal(page.url(), url)
      await press('Boards')
      await press('Remove')
      await press('Cancel')
      await press('Remove')
      await press('Remove board')
      await page.waitForURL(site.url + '#/board')
      await page.goto(url)
      await page.getByText(/no longer exists/).waitFor()
    } finally {
      await ctx.close()
    }
  })
}

test('a phone reaches Boards through More', async () => {
  const page = await site.browser.newPage({ hasTouch: true, viewport: { width: 390, height: 844 } })
  try {
    await page.goto(site.url)
    await page.getByRole('button', { name: 'More', exact: true }).tap()
    await page.getByRole('link', { name: 'Boards' }).tap()
    await page.waitForURL(site.url + '#/board')
    await page.getByRole('button', { name: 'Boards' }).tap()
    await page.getByRole('button', { name: 'New board' }).waitFor()
  } finally {
    await page.close()
  }
})

async function drag(page: Page, handle: Locator, dx: number, dy: number, touch: boolean) {
  const box = (await handle.boundingBox())!
  const x = box.x + box.width / 2, y = box.y + box.height / 2
  if (touch) {
    const session = await page.context().newCDPSession(page)
    await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] })
    // Give the gesture a duration. An instantaneous displacement is a fling and Chrome eats the tap after it.
    for (let n = 1; n <= 8; n++) {
      await page.waitForTimeout(25)
      await session.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: x + n * dx / 8, y: y + n * dy / 8 }] })
    }
    await page.waitForTimeout(130)
    await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
    await session.detach()
  } else {
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x + dx, y + dy, { steps: 8 })
    await page.mouse.up()
  }
}

for (const device of ['mouse', 'touch', 'keyboard']) {
  test(`only Arrange allows a move, resize, removal and addition by ${device}`, async () => {
    const touch = device === 'touch'
    const page = await site.browser.newPage({ viewport: { width: 2560, height: 720 }, hasTouch: touch, reducedMotion: 'reduce' })
    const { button, reach, press } = controls(page, touch)
    const use = (name: string) => device === 'mouse' ? button(name).click() : press(name)
    const id = ['aa', 'bb', 'cc'][['mouse','touch','keyboard'].indexOf(device)]
    const save = await page.request.post(site.url + 'api/boards/change', { data: { board: { id, name: device } } })
    assert.ok(save.ok())
    const errors: string[] = []
    page.on('pageerror', (e) => errors.push(e.message))
    const turn = async (name: string, key: string, dx: number, dy: number) => {
      const handle = button(name)
      if (device === 'keyboard') {
        await reach(handle)
        await page.keyboard.press(key)
      } else await drag(page, handle, dx, dy, touch)
    }
    const rectangle = () => page.locator('.tile.crew').boundingBox()
    try {
      await page.goto(site.url + '#/board/' + id)
      await page.locator('.waiting .blocked').waitFor()
      const before = await rectangle()
      assert.equal(await button('Move Agents').count(), 0)
      await use('Arrange')
      await use('Take off Agents')
      assert.equal(await page.locator('.tile.crew').count(), 0)
      await use('Add card')
      await use('Agents')
      assert.ok(await rectangle())
      await use('Cancel')
      assert.deepEqual(await rectangle(), before)
      await use('Arrange')
      const initial = (await rectangle())!
      const neighbour = (await page.locator('.tile.queue').boundingBox())!
      // This board is full: from the middle of the next card on, the two have changed places.
      await turn('Move Agents', 'ArrowRight', 424, 0)
      const moved = (await rectangle())!
      assert.ok(moved.x > initial.x + 180)
      assert.notDeepEqual(await page.locator('.tile.queue').boundingBox(), neighbour)
      await turn('Resize Agents', 'ArrowUp', 0, -56)
      const resized = (await rectangle())!
      assert.ok(resized.height < moved.height - 40)
      await use('Done')
      await button('Arrange').waitFor({ timeout: 5000 })
      await page.reload()
      await page.locator('.crew .entry').first().waitFor()
      assert.deepEqual(await rectangle(), resized)
      assert.equal(await button('Resize Agents').count(), 0)
      assert.deepEqual(errors, [])
    } finally {
      await page.close()
    }
  })
}

for (const touch of [true, false]) {
  const device = touch ? 'touch' : 'keyboard'
  test(`pin a filtered list by ${device}, keep it live, take it off and put it back`, async () => {
    const page = await site.browser.newPage({ viewport: { width: 2560, height: 720 }, hasTouch: touch, reducedMotion: 'reduce' })
    page.setDefaultTimeout(5000)
    const { use, press, reach } = controls(page, touch)
    const id = touch ? 'a1' : 'a2'
    const name = 'Boats ' + device
    const save = await page.request.post(site.url + 'api/boards/change', { data: { board: { id, name, cards: [] } } })
    assert.ok(save.ok())
    try {
      await page.addInitScript(() => {
        window.EventSource = class extends EventSource {
          constructor(url: string | URL) {
            super(url)
            window.addEventListener('change-tasks', () => this.dispatchEvent(new MessageEvent('message', { data: 'tasks' })))
          }
        }
      })
      await page.goto(site.url + '#/tasks?project=all')
      const input = page.getByLabel('Filter tasks by title')
      if (touch) await input.tap()
      else await reach(input)
      await page.keyboard.insertText('ticket')
      await page.locator('.column .task').first().waitFor()
      const url = page.url()
      await use(page.locator('header.bar .pin'))
      await press(name)
      await page.getByRole('dialog').waitFor({ state: 'hidden' })
      await use(page.getByRole('link', { name: 'Boards' }))
      await press('Boards')
      await use(page.getByRole('link', { name }))
      await page.waitForURL(site.url + '#/board/' + id)
      const tile = page.locator('.tile')
      await tile.locator('.task').first().waitFor()
      assert.match(await tile.innerText(), /Sell a ticket in one step/)
      const before = (await tile.boundingBox())!
      await press('Arrange')
      for (const [action, dx] of [['resize', 212], ['move', 212]] as const) {
        const handle = tile.locator('.' + action)
        if (touch) await drag(page, handle, dx, 0, true)
        else {
          await reach(handle)
          await page.keyboard.press('ArrowRight')
        }
      }
      const after = (await tile.boundingBox())!
      assert.ok(after.x > before.x + 180 && after.width > before.width + 180)
      await use(tile.locator('.off'))
      await press('Add card')
      await use(page.locator('#tray .row').filter({ hasText: 'ticket' }))
      await press('Done')
      await page.getByRole('button', { name: 'Arrange' }).waitFor()
      await page.reload()
      await tile.locator('.task').first().waitFor()
      await page.route('**/api/tasks', async (route) => {
        const answer = await (await route.fetch()).json()
        const original = answer.items.find((item: { title: string }) => item.title === 'Sell a ticket in one step')
        answer.items = [{ ...original, title: 'A changed ticket' }, { ...original, id: 'p-boat1', title: 'A lifeboat' }]
        await route.fulfill({ json: answer })
      })
      await page.evaluate(() => window.dispatchEvent(new Event('change-tasks')))
      await tile.getByText('A changed ticket').waitFor()
      assert.equal(await tile.locator('.task').count(), 1)
      await use(tile.getByRole('link', { name: 'All 1' }))
      assert.equal(page.url(), url)
    } finally {
      await page.close()
    }
  })
}

test('a board of references reads the task, epic, agent, search, graph and chart it was given', async () => {
  const page = await site.browser.newPage({ viewport: { width: 2560, height: 720 }, reducedMotion: 'reduce' })
  page.setDefaultTimeout(6000)
  const errors: string[] = []
  page.on('pageerror', (e) => errors.push(e.message))
  const save = await page.request.post(site.url + 'api/boards/change', { data: { board: { id: 'a3', name: 'Office', cards: [] } } })
  assert.ok(save.ok())
  async function pin(which: Locator) {
    await which.click()
    await page.getByRole('button', { name: 'Office', exact: true }).click()
    await page.getByRole('dialog', { name: 'Pin to a board' }).waitFor({ state: 'hidden' })
  }
  try {
    for (const id of ['p-5tb8e', 'p-0ff1c']) {
      await page.goto(site.url + '#/tasks?project=all&way=task:' + id)
      await pin(page.locator('.panel .tools .pin'))
    }
    await page.goto(site.url + '#/agents')
    const agent = page.locator('.hold').filter({ hasText: 'Fares for groups' }).first()
    await agent.hover()
    await pin(agent.locator('.pin'))
    await page.keyboard.press('Control+k')
    await page.getByLabel('Search tasks, memories, agents and calls').fill('ticket')
    await pin(page.locator('.ask .pin'))
    await page.keyboard.press('Escape')
    await page.goto(site.url + '#/objects?from=task:p-5tb8e')
    await pin(page.locator('.facts .pin'))
    await page.goto(site.url + '#/usage')
    await pin(page.locator('.stand').filter({ hasText: 'Processors' }).locator('.pin'))
    await page.goto(site.url + '#/board/a3')
    const card = (name: string) => page.locator('.tile').filter({ has: page.getByRole('heading', { name, exact: true }) })
    await card('Task').getByText('Sell a ticket in one step').waitFor()
    await card('Epic progress').getByText(/of [1-9].*finished/).waitFor()
    await card('Agent').getByText('Fares for groups').first().waitFor()
    await card('Search').locator('.hold').first().waitFor()
    await card('Around task:p-5tb8e').locator('.graph').waitFor()
    await card('Processors').locator('.number').waitFor()
    assert.equal(await page.locator('.tile').count(), 6)
    assert.deepEqual(errors, [])
  } finally {
    await page.close()
  }
})

test('a board catches up after a broken stream and after the screen wakes without reloading', async () => {
  const page = await site.browser.newPage({ reducedMotion: 'reduce' })
  page.setDefaultTimeout(8000)
  const board = { id: 'a4', name: 'Crossing' }
  const change = async (was: typeof board | null, next: typeof board) => {
    const saved = await page.request.post(site.url + 'api/boards/change', { data: { was, board: next } })
    assert.ok(saved.ok())
  }
  let documents = 0
  page.on('request', (r) => { if (r.resourceType() === 'document') documents++ })
  try {
    await change(null, board)
    // One successful connection ends. The next one reaches the example server.
    await page.route('**/api/news', (route) => route.fulfill({ contentType: 'text/event-stream', body: 'retry: 1800\n\n' }), { times: 1 })
    await page.goto(site.url + '#/board/a4')
    const gone = page.getByText(/Not live since/)
    await gone.waitFor()
    const changed = { ...board, name: 'Morning crossing' }
    await change(board, changed)
    await gone.waitFor({ state: 'hidden' })
    await page.getByRole('heading', { name: changed.name }).waitFor()
    const hidden = (value: boolean) => page.evaluate((value) => {
      Object.defineProperty(document, 'hidden', { configurable: true, value })
      document.dispatchEvent(new Event('visibilitychange'))
    }, value)
    await hidden(true)
    await change(changed, board)
    await hidden(false)
    await page.getByRole('heading', { name: board.name, exact: true }).waitFor()
    assert.equal(await page.locator('.tile').count(), 5)
    assert.equal(documents, 1)
  } finally {
    await page.close()
  }
})
