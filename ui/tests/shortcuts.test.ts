import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, before, test } from 'node:test'
import type { Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
const folder = mkdtempSync(join(tmpdir(), 'shortcuts-'))
before(async () => {
  // All three rows of ten, and one page beyond.
  for (const name of ['pier', 'quay']) {
    const at = join(folder, 'plugins', name)
    mkdirSync(at, { recursive: true })
    const pages = Array.from({ length: 10 }, (_, i) => `berth${i}`)
    writeFileSync(join(at, 'plugin.toml'), `interface = 1\nname = "${name}"\n` +
      pages.map((id) => `[pages.${id}]\nname = "${name} ${id}"`).join('\n'))
    writeFileSync(join(at, 'plugin.js'), `export const pages = {${pages.map((id) => `${id}(el) { el.textContent = "${id}" }`)}}`)
  }
  site = await praetorium(() => folder)
})
after(async () => {
  await site?.stop()
  rmSync(folder, { recursive: true, force: true })
})

const press = (page: Page, keys: string[]) => page.keyboard.press([...keys.slice(0, -1), 'Digit' + keys.at(-1)].join('+'))
const views = (page: Page) => page.locator('nav[aria-label=Views] a[aria-label]')
const caps = (page: Page) => page.getByRole('tooltip').locator('kbd').allTextContents()
const mac = process.platform === 'darwin'
const shortcuts = [...'1234567890'].map((digit) => [digit])
for (const modifier of ['Shift', 'Alt']) for (const digit of '1234567890') shortcuts.push([modifier, digit])

test('the first thirty views, including both plugins, open by the keys shown below their names', async () => {
  const page = await site.open('#/tasks')
  try {
    const menu = views(page)
    await menu.nth(shortcuts.length).waitFor()
    assert.equal(await menu.count(), shortcuts.length + 1)
    await page.evaluate(() => window.addEventListener('keydown', (event) => {
      if (event.shiftKey && event.code === 'Digit1') document.body.dataset.shiftOne = event.key
    }))
    // Scrolling the menu dismisses a tooltip. Show all the links at once.
    await page.setViewportSize({ width: 1920, height: await menu.first().evaluate((a) => a.parentElement!.scrollHeight) })
    const tip = page.getByRole('tooltip')
    for (const [i, expected] of shortcuts.entries()) {
      const link = menu.nth(i)
      const name = await link.getAttribute('aria-label')
      await link.hover()
      await tip.waitFor()
      const keys = await caps(page)
      assert.deepEqual(keys, mac && expected[0] === 'Alt' ? ['Option', expected[1]] : expected, name!)
      assert.equal((await tip.innerText()).split('\n')[0], name)
      if (keys.length === 2) await page.keyboard.down(expected[0])
      await page.keyboard.press('Digit' + keys.at(-1))
      assert.equal(await link.getAttribute('aria-current'), 'page', name!)
      if (keys.length === 2) await page.keyboard.up(expected[0])
    }
    assert.equal(await page.locator('body').getAttribute('data-shift-one'), '!')
    await menu.last().hover()
    await tip.waitFor()
    assert.deepEqual(await caps(page), [])
  } finally {
    await page.close()
  }
})

test('a shifted number takes precedence over the character it produces', async () => {
  const page = await site.open('#/start')
  try {
    await page.keyboard.press('5')
    const graph = page.locator('canvas[role=application]')
    await graph.focus()
    await graph.press('0')
    assert.match(page.url(), /#\/graph/)
    await graph.dispatchEvent('keydown', { code: 'Digit0', key: '0', shiftKey: true })
    assert.equal(await views(page).nth(19).getAttribute('aria-current'), 'page')
    await page.locator('body').dispatchEvent('keydown', { code: 'Digit7', key: '/', shiftKey: true })
    assert.equal(await views(page).nth(16).getAttribute('aria-current'), 'page')
  } finally {
    await page.close()
  }
})

test('typing stays in a field, but the search shortcut opens search without losing the text', async () => {
  const page = await site.open('#/tasks')
  try {
    const field = page.getByLabel('Filter tasks by title')
    await field.focus()
    for (const keys of shortcuts) await press(page, keys)
    await page.keyboard.type('cjk/')
    const typed = '1234567890!@#$%^&*()cjk/'
    assert.equal(await field.inputValue(), typed)
    assert.equal(await field.evaluate((el) => el === document.activeElement), true)
    assert.match(page.url(), /#\/tasks/)
    await page.keyboard.press('ControlOrMeta+k')
    const search = page.getByRole('dialog', { name: 'Search' })
    assert.ok(await search.isVisible())
    await page.keyboard.press('Escape')
    await search.waitFor({ state: 'hidden' })
    assert.equal(await field.inputValue(), typed)
  } finally {
    await page.close()
  }
})

test('the side bar action follows the shortcut, and search uses the same keycaps', async () => {
  const page = await site.open('#/tasks')
  try {
    const tip = page.getByRole('tooltip')
    await views(page).nth(3).hover()
    await tip.waitFor()
    assert.deepEqual((await tip.innerText()).split('\n'), ['Tasks', '4', 'Hide side bar'])
    await page.locator('.command').hover()
    await tip.waitFor()
    assert.deepEqual(await caps(page), [mac ? 'Cmd' : 'Ctrl', 'K'])
    assert.deepEqual(await page.locator('.command kbd').allTextContents(), await caps(page))
  } finally {
    await page.close()
  }
})

test('on a Mac, Control-K belongs to the field and Command-K opens search', async (t) => {
  const page = await site.browser.newPage()
  t.after(() => page.close())
  await page.addInitScript(() => Object.defineProperty(navigator, 'platform', { value: 'MacIntel' }))
  await page.goto(site.url + '#/tasks')
  const field = page.getByLabel('Filter tasks by title')
  await field.press('Control+k')
  assert.equal(await page.locator('dialog').count(), 0)
  assert.deepEqual(await page.locator('.command kbd').allTextContents(), ['Cmd', 'K'])
  await field.press('Meta+k')
  const help = await page.locator('dialog .tell').innerText()
  assert.match(help, /Option/)
  assert.match(help, /Cmd or Shift/)
  assert.doesNotMatch(help, /Ctrl|Alt/)
})

test('detail and board controls show their keys in the same tooltip', async () => {
  const page = await site.open('#/tasks?project=harbour&way=task:p-5tb8e')
  try {
    const tip = page.getByRole('tooltip')
    const check = async (selector: string, name: string, keys: string[]) => {
      await page.locator(selector).first().hover()
      await tip.getByText(name, { exact: true }).waitFor()
      assert.deepEqual(await caps(page), keys)
    }
    await check('.panel .tools .copy', 'Copy a reference to paste to an agent', ['C'])
    await check('.panel [aria-label="One step out"]', 'One step out', ['Escape'])
    await page.keyboard.press('Escape')
    await page.locator('.panel').waitFor({ state: 'detached' })
    await page.keyboard.press('5')
    await check('.graph .tools [aria-label="Zoom in"]', 'Zoom in', ['+'])
    await check('.graph .tools [aria-label="Zoom out"]', 'Zoom out', ['−'])
    const board = { id: 'aa', name: 'Basin', cards: [{ source: 'waiting', x: 0, y: 0, w: 4, h: 4 }] }
    const saved = await page.request.post(site.url + 'api/boards/change', { data: { board } })
    assert.ok(saved.ok(), await saved.text())
    await page.goto(site.url + '#/board/aa')
    await page.getByRole('button', { name: 'Arrange', exact: true }).click()
    await check('.tile .move', 'Move', ['←', '↑', '↓', '→'])
    await check('.tile .resize', 'Resize', ['←', '↑', '↓', '→'])
  } finally {
    await page.close()
  }
})

test('touch alone keeps the page names and leaves out keyboard hints', async () => {
  const page = await site.browser.newPage({ hasTouch: true, viewport: { width: 1024, height: 768 } })
  try {
    await page.goto(site.url + '#/tasks')
    const link = views(page).nth(3)
    await link.hover()
    await page.getByRole('tooltip').getByText('Tasks', { exact: false }).waitFor()
    assert.equal(await page.locator('kbd').count(), 0)
    await page.locator('.command').tap()
    assert.doesNotMatch(await page.locator('dialog .tell').innerText(), /Shift|Alt|Option|Ctrl|Cmd/)
  } finally {
    await page.close()
  }
})
