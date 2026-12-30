// A board within a page of somebody else, as a program that shows a web address in a widget does it, used by finger: it
// loads, stays live, and does all it does in a window of its own.
import assert from 'node:assert/strict'
import { appendFileSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { createServer, type Server } from 'node:http'
import type { AddressInfo } from 'node:net'
import { join } from 'node:path'
import { after, before, test } from 'node:test'
import { pathToFileURL } from 'node:url'
import { chromium, type Frame, type Locator, type Page } from 'playwright-core'
import { praetorium, scroll, type Praetorium } from './praetorium.ts'

let site: Praetorium
let around: Server
let other: string
const widget = (address: string, width: number, height: number) =>
  `<!doctype html><body style="margin:0;background:#234"><textarea style="position:fixed;top:0;opacity:0;pointer-events:none"></textarea><iframe src="${address}" style="display:block;border:0;width:${width}px;height:${height}px"></iframe>`
before(async () => {
  site = await praetorium()
  // Under another name of this machine, which for a browser is another site.
  around = createServer((asked, answer) => {
    const { searchParams: size } = new URL(asked.url!, 'http://localhost')
    answer.setHeader('content-type', 'text/html')
    answer.end(widget(`${site.url}#/board/${size.get('board')}`, Number(size.get('w')), Number(size.get('h'))))
  }).listen(0, '127.0.0.1')
  await new Promise((done) => around.once('listening', done))
  other = `http://localhost:${(around.address() as AddressInfo).port}/`
})
after(async () => {
  around?.close()
  await site?.stop()
})

const make = async (page: Page, board: object) => {
  const saved = await page.request.post(`${site.url}api/boards/change`, { data: { board } })
  assert.ok(saved.ok(), await saved.text())
}
async function drag(page: Page, from: Locator, dx: number, dy: number) {
  const box = (await from.boundingBox())!
  const [x, y] = [box.x + box.width / 2, box.y + Math.min(box.height / 2, 200)]
  const cdp = await page.context().newCDPSession(page)
  const send = (type: string, touchPoints: object[]) => cdp.send('Input.dispatchTouchEvent', { type: type as 'touchStart', touchPoints: touchPoints as { x: number; y: number }[] })
  await send('touchStart', [{ x, y }])
  for (let n = 1; n <= 8; n++) {
    await page.waitForTimeout(25)
    await send('touchMove', [{ x: x + (n * dx) / 8, y: y + (n * dy) / 8 }])
  }
  await page.waitForTimeout(130)
  await send('touchEnd', [])
  await cdp.detach()
}
async function inside(page: Page): Promise<Frame> {
  const frame = await (await page.locator('iframe').elementHandle())!.contentFrame()
  await frame!.locator('.waiting .question').waitFor({ timeout: 8000 })
  return frame!
}

for (const [width, height] of [[2560, 720], [1280, 720], [840, 720]])
  test(`a board in a frame of ${width} by ${height} on a page of another site does by finger what it does in a window`, async () => {
    const context = await site.browser.newContext({ viewport: { width, height }, hasTouch: true, reducedMotion: 'reduce' })
    const page = await context.newPage()
    page.setDefaultTimeout(8000)
    const wrong: string[] = []
    page.on('pageerror', (e) => wrong.push(e.message))
    try {
      const id = `f${width}`
      await make(page, { id, name: `Frame ${width}` })
      await page.goto(`${other}?board=${id}&w=${width}&h=${height}`)
      const frame = await inside(page)
      const button = (name: string) => frame.getByRole('button', { name, exact: true })

      // In, and back.
      await frame.locator('.waiting .question').tap()
      await frame.locator('.panel .inner').waitFor()
      await frame.locator('.panel').getByRole('button', { name: 'One step out' }).tap()
      await frame.locator('.panel').waitFor({ state: 'detached' })

      // A list within a card.
      const list = frame.locator('.crew .content')
      await list.evaluate((one) => one.append(Object.assign(document.createElement('div'), { style: 'height: 900px' })))
      await scroll(frame, list, () => drag(page, list, 0, -160))
      assert.ok((await list.evaluate((one) => one.scrollTop)) > 60, 'the list goes with the finger')
      await list.evaluate((one) => ((one.scrollTop = 0), one.lastElementChild!.remove()))

      // A reference, although a page of another site keeps the clipboard from it.
      await frame.locator('.waiting .hold .copy').first().tap()
      await frame.getByText(/^Copied/).waitFor()
      await page.locator('textarea').focus()
      await page.keyboard.press('ControlOrMeta+v')
      assert.match(await page.locator('textarea').inputValue(), /^claude:.*Fares for groups/)

      // Arranged, and kept.
      const crew = frame.locator('.tile.crew')
      await button('Arrange').tap()
      const first = (await crew.boundingBox())!
      await drag(page, button('Resize Agents'), 0, -Math.round(first.height / 3))
      const smaller = (await crew.boundingBox())!
      assert.ok(smaller.height < first.height - 40, `${first.height} to ${smaller.height}`)
      await drag(page, button('Move Agents'), 0, Math.round(first.height / 3))
      const moved = (await crew.boundingBox())!
      assert.ok(Math.abs(moved.y - smaller.y) > 40, `${smaller.y} to ${moved.y}`)
      await button('Done').tap()
      await button('Arrange').waitFor()
      await page.reload()
      assert.deepEqual(await (await inside(page)).locator('.tile.crew').boundingBox(), moved)
      assert.deepEqual(wrong, [])
    } finally {
      await context.close()
    }
  })

test('a board in a frame shows also where the browser blocks the cookies of other sites, and with them what it keeps', async () => {
  const profile = join(import.meta.dirname, `../../target/blocks-${process.pid}`)
  mkdirSync(join(profile, 'Default'), { recursive: true })
  writeFileSync(join(profile, 'Default/Preferences'), JSON.stringify({ profile: { cookie_controls_mode: 1, block_third_party_cookies: true } }))
  const context = await chromium.launchPersistentContext(profile, { channel: 'chrome', headless: true, viewport: { width: 1280, height: 720 } })
  try {
    const page = await context.newPage()
    const wrong: string[] = []
    page.on('pageerror', (e) => wrong.push(e.message))
    await make(page, { id: 'fb', name: 'Blocked' })
    await page.goto(`${other}?board=fb&w=1280&h=720`)
    const frame = await inside(page)
    assert.match(await frame.evaluate(() => { try { return `kept ${localStorage.length}` } catch (e) { return (e as Error).name } }), /SecurityError/)
    await frame.locator('.waiting .question').click()
    await frame.locator('.panel .inner').waitFor()
    assert.deepEqual(wrong, [])
  } finally {
    await context.close()
    rmSync(profile, { recursive: true, force: true, maxRetries: 10 })
  }
})

test('a board in a frame of a file stays live, and what is pinned within the frame comes onto it', async () => {
  const file = join(import.meta.dirname, `../../target/widget-${process.pid}.html`)
  const context = await site.browser.newContext({ viewport: { width: 1280, height: 720 }, hasTouch: true, reducedMotion: 'reduce' })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  try {
    await make(page, { id: 'fa', name: 'From a file' })
    writeFileSync(file, widget(`${site.url}#/board/fa`, 1280, 720))
    await page.goto(pathToFileURL(file).href)
    let frame = await inside(page)
    const { live } = await (await page.request.get(`${site.url}api/agents?live=true`)).json()
    const asks = live.find((one: { doing: { questions?: string[] }[] }) => one.doing.some((step) => step.questions))
    const answered = { type: 'user', timestamp: new Date().toISOString(), message: { role: 'user', content: [{ type: 'tool_result', tool_use_id: asks.doing.find((step: { questions?: string[] }) => step.questions).id, content: 'Yes.' }] } }
    appendFileSync(asks.file, `${JSON.stringify(answered)}\n`)
    await frame.locator('.waiting .question').waitFor({ state: 'detached' })
    // From another view within the same frame.
    await frame.evaluate(() => (location.hash = '#/tasks?project=all'))
    await frame.locator('header.bar .pin').tap()
    await frame.getByRole('button', { name: 'From a file' }).tap()
    await frame.evaluate(() => (location.hash = '#/board/fa'))
    await frame.locator('.tile').nth(5).waitFor()
  } finally {
    await context.close()
    rmSync(file, { force: true })
  }
})
