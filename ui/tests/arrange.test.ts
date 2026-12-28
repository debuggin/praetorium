import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Locator, Page } from 'playwright-core'
import { officina, type Officina } from './officina.ts'

let site: Officina
before(async () => (site = await officina()))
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
      await page.locator('dialog').waitFor({ state: 'hidden' })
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
      await turn('Move Agents', 'ArrowRight', 212, 0)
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
