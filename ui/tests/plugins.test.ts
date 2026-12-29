// Plugins in the pages: the example that the documentation has one copy, on a wide screen, a phone and in a board's own window,
// by day and by night; and plugins with a fault, which say so in their own place while everything else works.
import assert from 'node:assert/strict'
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { createServer, type Server } from 'node:http'
import type { AddressInfo } from 'node:net'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { after, before, test } from 'node:test'
import type { BrowserContextOptions, Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
let source: Server
let folder: string
/** What the source answers now, and how often it was asked. */
let level: number | string | null = 3
let asked: string[] = []

const PIER = `
interface = 1
name = "Pier"
[pages.water]
name = "Water"
[widgets.gauge]
name = "Gauge"
page = "water"
[details.mark]
name = "Mark"
[sources.gauge]
kind = "http"
url = "http://127.0.0.1:1"
[queries.level]
source = "gauge"
every = 1
path = "/level"
params = { at = "{{at}}" }
values = { at = "text" }
`
const SCRIPT = `
const say = (element, text) => element.querySelector('output').textContent = text
const around = ({ theme, phone, words }) => JSON.stringify({ theme, phone, words })
export const pages = {
  water(element, praetorium) {
    element.innerHTML = '<output></output><p class="around"></p><button class="fault">Fault</button><button class="late">Late</button><button class="more">More</button>'
    const change = () => (element.querySelector('.around').textContent = around(praetorium))
    change()
    element.querySelector('.fault').onclick = () => nowhere.near()
    element.querySelector('.late').onclick = async () => { throw new Error('too late') }
    element.querySelector('.more').onclick = () => praetorium.set({ at: 'pier' })
    element.append(praetorium.link(praetorium.own('mark', 'a/b ~ c?d#e'), 'A mark'))
    praetorium.live('level', { at: "quay's; end" }, ({ json }) => say(element, 'level ' + json.level))
    return { change, end: () => (window.ended = (window.ended ?? 0) + 1) }
  },
}
export const widgets = {
  gauge(element, praetorium) {
    const { at } = praetorium.words
    element.innerHTML = '<output></output>'
    if (at) {
      const again = Object.assign(document.createElement('button'), { className: 'pill', textContent: 'Take pier' })
      again.onclick = () => praetorium.set({ at: 'pier' })
      const fault = Object.assign(document.createElement('button'), { className: 'pill', textContent: 'Fault' })
      fault.onclick = () => nowhere.near()
      element.append(again, fault)
      praetorium.title('Gauge at ' + at)
      return void praetorium.live('level', { at }, ({ json }) => say(element, at + ' ' + json.level))
    }
    const choose = Object.assign(document.createElement('button'), { className: 'pill', textContent: 'Quay', disabled: !praetorium.sets })
    choose.onclick = () => praetorium.set({ at: 'quay' })
    element.append(choose)
  },
}
export const details = {
  mark(element, praetorium) {
    praetorium.title('The mark')
    element.textContent = 'id ' + praetorium.id
    element.append(praetorium.link('task:p-5tb8e', 'Its task'))
  },
}
`
const one = (name: string, more = '') => `interface = 1\nname = "${name}"\n[pages.one]\nname = "${name}"\n[widgets.one]\nname = "${name}"\n${more}`
/** Each with what it says of itself. */
const FAULTS: Record<string, { about: string; script?: string; says: RegExp }> = {
  syntax: { about: one('Syntax'), script: 'export const pages = {', says: /^SyntaxError: / },
  throws: { about: one('Throws'), script: 'export const pages = {\n  one() { nowhere.near() } }', says: /^ReferenceError: nowhere is not defined \(plugin\.js:2\)$/ },
  nothing: { about: one('Nothing'), script: 'export const widgets = {}', says: /^plugin\.js does not give a function for this, as export const pages = \{ one\(element, praetorium\)/ },
  newer: { about: 'interface = 9', says: /^It is written for interface 9 of plugins/ },
  toml: { about: 'interface = 1\nname = ', says: /^Its plugin\.toml is not right\./ },
  away: {
    about: one('Away', '[sources.far]\nkind = "greptimedb"\nurl = "http://127.0.0.1:1/v1/sql"\n[queries.q]\nsource = "far"\nsql = "SELECT 1"'),
    script: "export const pages = { one: (element, praetorium) => void praetorium.live('q', {}, () => {}) }",
    says: /^far does not answer at http:\/\/127\.0\.0\.1:1\/v1\/sql: /,
  },
  unknown: { about: one('Unknown'), script: "export const pages = { one: (element, praetorium) => void praetorium.live('drop', {}, () => {}) }", says: /^The plugin\.toml of unknown has no query drop\.$/ },
}

before(async () => {
  source = createServer((asks, answer) => {
    asked.push(asks.url!)
    answer.statusCode = level === null ? 503 : 200
    answer.end(level === null ? 'dry' : JSON.stringify({ level }))
  }).listen(0, '127.0.0.1')
  await new Promise((done) => source.once('listening', done))
  folder = mkdtempSync(join(tmpdir(), 'praetorium-plugins-'))
  const add = (name: string, about: string, script = '') => {
    mkdirSync(join(folder, 'plugins', name), { recursive: true })
    writeFileSync(join(folder, 'plugins', name, 'plugin.toml'), about)
    writeFileSync(join(folder, 'plugins', name, 'plugin.js'), script)
  }
  add('pier', PIER, SCRIPT)
  for (const [name, { about, script }] of Object.entries(FAULTS)) add(name, about, script)
  cpSync(resolve(import.meta.dirname, '../../examples/plugin'), join(folder, 'plugins/example'), { recursive: true })
  site = await praetorium((port) => {
    writeFileSync(join(folder, 'settings.toml'), `[plugins.example.sources.praetorium]\nurl = 'http://127.0.0.1:${port}'\n[plugins.pier.sources.gauge]\nurl = 'http://127.0.0.1:${(source.address() as AddressInfo).port}'\n`)
    return folder
  })
})
after(async () => {
  source?.close()
  await site?.stop()
  if (folder) rmSync(folder, { recursive: true, force: true })
})

async function on(options: BrowserContextOptions, look: (page: Page) => Promise<void>) {
  const context = await site.browser.newContext({ reducedMotion: 'reduce', ...options })
  try {
    const page = await context.newPage()
    page.setDefaultTimeout(10_000)
    await look(page)
  } finally {
    await context.close()
  }
}
const drawn = (page: Page, plugin: string) => page.locator(`.plugin[data-plugin=${plugin}]`)
/** One goes there without loading the page anew. */
const go = (page: Page, address: string) => page.evaluate((to) => void (location.hash = to), address)

for (const colorScheme of ['dark', 'light'] as const)
  for (const [name, options] of Object.entries({ 'a wide screen': { viewport: { width: 1600, height: 900 } }, 'a phone': { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true } }))
    test(`the example has its page and its card on ${name}, ${colorScheme}`, () => on({ ...options, colorScheme }, async (page) => {
      const wrong: string[] = []
      page.on('pageerror', (e) => wrong.push(e.message))
      await page.goto(site.url)
      if (name === 'a phone') await page.getByRole('button', { name: 'More' }).tap()
      await page.getByRole('link', { name: 'Calls about', exact: true }).click()
      const own = drawn(page, 'example')
      await own.locator('.example-list a').first().waitFor()
      const all = Number(await own.locator('.push > span').innerText())
      const { total } = await (await page.request.get(`${site.url}api/calls?q=ferry`)).json()
      assert.ok(total > 0 && total < all, `${total} of ${all}`)
      await own.getByPlaceholder('A word').fill('ferry')
      await page.waitForFunction((n) => document.querySelector('.plugin .push > span')!.textContent === String(n), total)
      assert.match(page.url(), /#\/plugin\/example\/calls\?word=ferry$/)
      // A row of it opens at the side, and the page stands as it was when that is closed.
      await own.locator('.example-list a').first().click()
      await page.locator('.panel .inner h1').waitFor()
      assert.match(page.url(), /way=call:\d+/)
      await page.locator('.panel').getByRole('button', { name: 'One step out' }).click()
      await page.locator('.panel').waitFor({ state: 'detached' })
      assert.equal(await own.getByPlaceholder('A word').inputValue(), 'ferry')
      const seen = await page.evaluate(() => ({ wide: document.documentElement.scrollWidth <= innerWidth, colour: getComputedStyle(document.querySelector('.plugin .card')!).backgroundColor }))
      assert.deepEqual(seen, { wide: true, colour: colorScheme === 'dark' ? 'rgb(21, 21, 23)' : 'rgb(251, 250, 246)' })
      // As a widget it fills the window by itself.
      await page.goto(`${site.url}#/card/plugin/example/latest?word=ferry`)
      await page.getByRole('heading', { name: 'Calls about ferry' }).waitFor()
      await page.waitForFunction((n) => document.querySelector('.plugin .number')!.textContent === String(n), total)
      assert.equal(await page.locator('nav, .line').count(), 0)
      assert.deepEqual(wrong, [])
    }))

const save = async (page: Page, data: object) => {
  const answer = await page.request.post(`${site.url}api/boards/change`, { data })
  assert.ok(answer.ok(), await answer.text())
}

test('a widget is added to a board, is arranged, and stands in the window of the board', () => on({ viewport: { width: 1600, height: 900 } }, async (page) => {
  await save(page, { board: { id: 'e1', name: 'Pier', cards: [{ source: 'crew', x: 0, y: 0, w: 6, h: 12 }] } })
  await page.goto(`${site.url}#/board/e1`)
  await page.getByRole('button', { name: 'Arrange' }).click()
  await page.getByRole('button', { name: 'Add card' }).click()
  await page.locator('#tray').getByRole('button', { name: 'Gauge', exact: true }).click()
  await page.getByRole('button', { name: 'Done' }).click()
  // Something is chosen in the card, and the board keeps it.
  await drawn(page, 'pier').getByRole('button', { name: 'Quay' }).click()
  await page.getByRole('heading', { name: 'Gauge at quay' }).waitFor()
  await drawn(page, 'pier').getByText('quay 3').waitFor()
  const { boards } = await (await page.request.get(`${site.url}api/boards`)).json()
  assert.deepEqual(boards.find(({ id }: { id: string }) => id === 'e1').cards.map(({ source }: { source: string }) => source), ['crew', 'plugin:pier/gauge?at=quay'])
  // Then another one can be added, and the addresses for other programs have both.
  await page.getByRole('button', { name: 'Arrange' }).click()
  await page.getByRole('button', { name: 'Add card' }).click()
  await page.locator('#tray').getByRole('button', { name: 'Gauge', exact: true }).waitFor()
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Cancel' }).click()
  await page.getByRole('button', { name: 'Boards', exact: true }).click()
  await page.getByRole('button', { name: 'Widget addresses' }).click()
  await page.getByRole('button', { name: 'Copy widget address of Gauge - quay' }).getByText('#/card/plugin/pier/gauge?at=quay').waitFor()
  // In the window that Praetorium opens for the board.
  await page.goto(`${site.url}?app=1#/board/e1`)
  await page.getByRole('heading', { name: 'Gauge at quay' }).waitFor()
  await drawn(page, 'pier').getByText('quay 3').waitFor()
  await page.getByRole('link', { name: 'Water' }).click()
  await drawn(page, 'pier').getByText('level 3').waitFor()
  assert.match(page.url(), /#\/plugin\/pier\/water\?at=quay&board=board\/e1$/)
  assert.equal(await page.locator('.around').innerText(), JSON.stringify({ theme: 'dark', phone: false, words: { at: 'quay' } }).replace('dark', await page.evaluate(() => document.documentElement.dataset.theme!)))
  await page.getByRole('link', { name: 'Go back' }).click()
  await page.getByRole('heading', { name: 'Gauge at quay' }).waitFor()
}))

test('of several cards of one plugin only the one with the fault says so', () => on({ viewport: { width: 1600, height: 900 } }, async (page) => {
  await save(page, { board: { id: 'e3', name: 'Gauges', cards: ['quay', 'pier'].map((at, n) => ({ source: `plugin:pier/gauge?at=${at}`, x: 6 * n, y: 0, w: 6, h: 12 })) } })
  await page.goto(`${site.url}#/board/e3`)
  const [quay, pier] = ['quay', 'pier'].map((at) => page.locator(`[data-glide="plugin:pier/gauge?at=${at}"]`))
  await pier.getByText('pier 3').waitFor()
  // The one is refused by the board, the other happens in the plugin itself.
  await quay.getByRole('button', { name: 'Take pier' }).click()
  await quay.getByRole('alert').getByText('This board has such a card already.').waitFor()
  assert.equal(await pier.getByRole('alert').count(), 0)
  await pier.getByRole('button', { name: 'Fault' }).click()
  await pier.getByRole('alert').getByText('ReferenceError: nowhere is not defined').waitFor()
  assert.equal(await quay.getByRole('alert').getByText('ReferenceError').count(), 0)
}))

test('a board with a card of a plugin that is gone says so, and lets go of it', () => on({ viewport: { width: 1600, height: 900 } }, async (page) => {
  await save(page, { board: { id: 'e2', name: 'Wreck', cards: [{ source: 'crew', x: 0, y: 0, w: 6, h: 12 }, { source: 'plugin:wreck/hull?deck=2', x: 6, y: 0, w: 6, h: 12 }] } })
  await page.goto(`${site.url}#/board/e2`)
  await drawn(page, 'wreck').getByText("The plugin wreck is not in Praetorium's folder for plugins.").waitFor()
  await page.locator('.crew .entry').first().waitFor()
  await page.getByRole('button', { name: 'Arrange' }).click()
  await page.locator('[data-glide^="plugin:wreck"]').getByRole('button', { name: /^(Take|Remove)/ }).click()
  await page.getByRole('button', { name: 'Done' }).click()
  await drawn(page, 'wreck').waitFor({ state: 'detached' })
  const { boards } = await (await page.request.get(`${site.url}api/boards`)).json()
  const left = boards.find(({ id }: { id: string }) => id === 'e2')
  assert.deepEqual([left.cards.length, left.shelf], [1, []])
}))

test('what a plugin shows is live, also when its source was away, and ends with its place', () => on({ viewport: { width: 1600, height: 900 } }, async (page) => {
  level = 3
  await page.goto(`${site.url}#/plugin/pier/water`)
  const own = drawn(page, 'pier')
  await own.getByText('level 3').waitFor()
  assert.equal(decodeURIComponent(asked.at(-1)!), "/level?at=quay's; end")
  level = 4
  await own.getByText('level 4').waitFor()
  level = null
  await own.getByRole('alert').getByText('gauge: it answers 503. dry').waitFor()
  assert.equal(await own.getByText('level 4').count(), 1, 'what was known stays')
  level = 5
  await own.getByText('level 5').waitFor()
  assert.equal(await own.getByRole('alert').count(), 0)
  // It hears when words, light or size are others.
  await own.getByRole('button', { name: 'More' }).click()
  await own.getByText('"words":{"at":"pier"}').waitFor()
  await page.emulateMedia({ colorScheme: 'dark' })
  await own.getByText('"theme":"dark"').waitFor()
  await page.setViewportSize({ width: 500, height: 900 })
  await own.getByText('"phone":true').waitFor()
  await page.setViewportSize({ width: 1600, height: 900 })
  await page.goBack()
  await own.getByText('"words":{}').waitFor()
  // Its own detail, with a sign of each kind in the id, and one more step in from there.
  await own.getByRole('link', { name: 'A mark' }).click()
  await page.getByText('id a/b ~ c?d#e').waitFor()
  assert.equal(await page.locator('.panel h1').innerText(), 'The mark')
  assert.equal(await page.locator('.path [aria-current=page]').innerText(), 'The mark')
  assert.equal(await own.first().getByRole('link', { name: 'A mark' }).getAttribute('aria-current'), 'true')
  await page.reload()
  await page.getByText('id a/b ~ c?d#e').waitFor()
  await page.locator('.panel').getByRole('link', { name: 'Its task' }).click()
  await page.waitForURL(/way=plugin:pier\/mark\/.*~task:p-5tb8e$/)
  await go(page, '#/usage')
  await page.waitForFunction(() => (window as unknown as { ended?: number }).ended === 1)
  await page.waitForTimeout(1500)
  const before = asked.length
  await page.waitForTimeout(2500)
  assert.equal(asked.length, before, 'nobody looks, and nothing is asked')
}))

test('a plugin with a fault says what is wrong in its own place, and all others work', () => on({ viewport: { width: 1600, height: 900 } }, async (page) => {
  await page.goto(site.url)
  for (const [name, { says }] of Object.entries(FAULTS)) {
    const broken = ['newer', 'toml'].includes(name)
    await go(page, `#/plugin/${name}${broken ? '' : '/one'}`)
    const alert = drawn(page, name).getByRole('alert')
    await alert.waitFor()
    assert.match((await alert.locator('p').innerText()).trim(), says, name)
    assert.equal(await page.locator('nav[aria-label=Views] [aria-current=page]').count(), 1, `${name} stands in the menu`)
    // The rest of the page goes on.
    await go(page, '#/plugin/pier/water')
    await drawn(page, 'pier').getByText(/level \d/).waitFor()
  }
  // One that nobody caught, while what is there stays.
  const own = drawn(page, 'pier')
  await own.getByRole('button', { name: 'Fault' }).click()
  await own.getByRole('alert').getByText(/^ReferenceError: nowhere is not defined \(plugin\.js:\d+\)$/).waitFor()
  await own.getByRole('button', { name: 'Late' }).click()
  await own.getByRole('alert').getByText(/^too late \(plugin\.js:\d+\)$/).waitFor()
  assert.match(await own.locator('output').innerText(), /level/)
  await go(page, '#/plugin/pier/nowhere')
  await own.getByText('Pier has no page nowhere.').waitFor()
  await go(page, '#/tasks')
  await page.locator('.view a.task, .view .task').first().waitFor()
}))

test('what is hidden on private pages is hidden in what a plugin shows', () => on({ viewport: { width: 1600, height: 900 } }, async (page) => {
  level = 'by mate@jetty.example at 10.15.5.32'
  for (const [address, shown] of [['', level], ['?private=1', 'by username@localhost at 192.0.2.']]) {
    await page.goto(`${site.url}${address}#/plugin/pier/water`)
    await drawn(page, 'pier').getByText(`level ${shown}`).waitFor()
  }
  level = 3
}))
