// Text can be selected and copied everywhere with the mouse, and a click does what it always did.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Locator, Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'
import { PAGES, drag, selected, survey } from './survey.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

const WAY = /[?&]way=/
const clipboard = (page: Page) => page.evaluate(() => navigator.clipboard.readText())
/** Where the text in an element begins and ends, and its middle line. */
async function ends(element: Locator) {
  return element.evaluate((element) => {
    const range = document.createRange()
    range.selectNodeContents(element)
    const box = range.getClientRects()[0]
    return { left: box.x, right: box.right, y: box.y + box.height / 2 }
  })
}
async function over(page: Page, element: Locator) {
  const { left, right, y } = await ends(element)
  await drag(page, [left + 0.5, y], [right - 0.5, y])
}
async function onPage(address: string, look: (page: Page) => Promise<void>) {
  const page = await site.open(address)
  try {
    await look(page)
  } finally {
    await page.close()
  }
}
const titles = (page: Page) => page.locator('.agent .name')
const rowOf = (page: Page, title: string) => page.locator('.hold', { has: page.locator('.name', { hasText: title }) }).first()

test('a title in the agents list is selected by a drag and copied', () =>
  onPage('#/agents', async (page) => {
    const title = titles(page).filter({ hasText: 'Fares for groups' }).first()
    await over(page, title)
    assert.equal(await selected(page), 'Fares for groups')
    assert.doesNotMatch(page.url(), WAY, 'the click that ended it opened nothing')
    await page.keyboard.press('Control+c')
    assert.equal(await clipboard(page), 'Fares for groups')

    // c alone copies a reference, but not in place of a text that is selected.
    await page.keyboard.press('c')
    await page.waitForTimeout(150)
    assert.equal(await clipboard(page), 'Fares for groups')
    // The right button leaves the selection to its menu.
    const { left, y } = await ends(title)
    await page.mouse.click(left + 30, y, { button: 'right' })
    assert.equal(await selected(page), 'Fares for groups')
    await page.keyboard.press('Escape')

    // The next click lets go of the text and opens, here on the text itself.
    await page.mouse.click(left + 30, y)
    await page.waitForURL(WAY)
    assert.equal(await selected(page), '')
    assert.match(page.url(), /way=agent:0a1b2c3d-0000-4000-8000-000000000001\/a11fare0000000001$/)
  }))

test('a drag goes over three rows', () =>
  onPage('#/agents', async (page) => {
    const names = (await titles(page).allTextContents()).slice(0, 3)
    const [first, third] = [await ends(titles(page).nth(0)), await ends(titles(page).nth(2))]
    await drag(page, [first.left + 0.5, first.y], [third.right - 0.5, third.y])
    const text = await selected(page)
    assert.ok(text.startsWith(names[0]) && text.includes(names[1]) && text.endsWith(names[2]), text)
    assert.doesNotMatch(page.url(), WAY)
    // The page goes on living below it: the clock of the silences ticks every ten seconds.
    await page.waitForTimeout(10_500)
    const later = await selected(page)
    assert.ok(names.every((name) => later.includes(name)), later)
  }))

test('two clicks take a word and three the whole text, though the first one opens the panel', () =>
  onPage('#/agents', async (page) => {
    const title = titles(page).filter({ hasText: 'Fares for groups' }).first()
    for (const [clicks, text] of [[2, 'Fares'], [3, 'Fares for groups']] as const) {
      const { left, y } = await ends(title)
      await page.mouse.click(left + 10, y, { clickCount: clicks })
      assert.equal((await selected(page)).trim(), text)
      assert.match(page.url(), /way=agent:0a1b2c3d-0000-4000-8000-000000000001\/a11fare0000000001$/)
      await page.goBack()
      await page.waitForTimeout(500)
    }
    // And where a click opens nothing new.
    await title.click()
    await page.waitForTimeout(600)
    const now = await ends(title)
    await page.mouse.dblclick(now.left + 10, now.y)
    assert.equal((await selected(page)).trim(), 'Fares')
    await page.mouse.click(now.left + 10, now.y, { clickCount: 3 })
    assert.match(await selected(page), /^Fares for groups/)
  }))

test('every other way to use a row is as it was', () =>
  onPage('#/agents', async (page) => {
    const [fares, spring] = [rowOf(page, 'Fares for groups'), rowOf(page, 'Spring at the ticket office')]
    const at = async (row: Locator) => {
      const { left, y } = await ends(row.locator('.name'))
      return [left + 20, y] as const
    }
    // Ctrl chooses a row, Shift those up to it, and no text is selected by it.
    await page.keyboard.down('Control')
    await page.mouse.click(...(await at(fares)))
    await page.keyboard.up('Control')
    assert.equal(await page.locator('.picked').count(), 1)
    await page.keyboard.down('Shift')
    await page.mouse.click(...(await at(page.locator('.hold').nth(3))))
    await page.keyboard.up('Shift')
    assert.ok((await page.locator('.picked').count()) > 1)
    assert.equal(await selected(page), '')
    assert.doesNotMatch(page.url(), WAY)
    await page.keyboard.press('Escape')
    assert.equal(await page.locator('.picked').count(), 0)

    // The middle button opens a tab.
    const [tab] = await Promise.all([page.context().waitForEvent('page'), page.mouse.click(...(await at(spring)), { button: 'middle' })])
    await tab.waitForURL(WAY)
    await tab.close()
    assert.doesNotMatch(page.url(), WAY)

    // The glyph copies a reference.
    await page.mouse.move(...(await at(fares)))
    await fares.locator('.copy').click()
    await page.waitForTimeout(150)
    assert.match(await clipboard(page), /^agent:|Fares for groups/)

    // A click opens and leaves the keyboard there: c copies its reference, j and k go on in the list, also when some
    // text is selected, and Enter goes into the panel.
    await page.mouse.click(...(await at(fares)))
    await page.waitForURL(/a11fare0000000001$/)
    assert.equal(await page.evaluate(() => (document.activeElement as HTMLElement).dataset.in), 'agent:0a1b2c3d-0000-4000-8000-000000000001/a11fare0000000001')
    await page.evaluate(() => navigator.clipboard.writeText(''))
    await page.keyboard.press('c')
    await page.waitForTimeout(150)
    assert.match(await clipboard(page), /Fares for groups/)
    await page.waitForTimeout(400)
    await over(page, titles(page).filter({ hasText: 'Spring at the ticket office' }))
    const before = page.url()
    await page.keyboard.press('j')
    await page.waitForURL((url) => url.href !== before)
    await fares.locator('a').focus()
    await page.keyboard.press('Enter')
    await page.waitForURL(/a11fare0000000001$/)
    await page.waitForFunction(() => document.activeElement?.closest('.panel'))
  }))

test('a row in the search box is selected, and a click opens it', () =>
  onPage('#/start', async (page) => {
    await page.keyboard.press('/')
    await page.locator('dialog input').fill('timetable')
    const title = page.locator('dialog .row .title').first()
    await title.waitFor()
    await page.waitForTimeout(500)
    await over(page, title)
    assert.equal((await selected(page)).trim(), (await title.textContent())!.trim())
    assert.ok(await page.locator('dialog').isVisible())
    await title.click()
    await page.waitForURL(WAY)
  }))

for (const [name, address] of Object.entries(PAGES))
  test(`all text can be selected: ${name}`, () =>
    onPage(address, async (page) => {
      const { kinds, wrong } = await survey(page)
      assert.ok(kinds.length > 2, 'there is text')
      assert.deepEqual(wrong, [])
    }))
