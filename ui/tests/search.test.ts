// The project is named once above the answers, or beside each when there are several.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

const paste = (page: Page, text: string) =>
  page.locator('dialog input').evaluate((input, text) => {
    const clipboardData = new DataTransfer()
    clipboardData.setData('text/plain', text)
    input.dispatchEvent(new ClipboardEvent('paste', { clipboardData, cancelable: true }))
  }, text)

for (const phone of [false, true]) {
  const where = phone ? 'phone' : 'wide'
  async function search() {
    const page = await site.browser.newPage(phone ? { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true } : {})
    await page.goto(site.url + '#/start')
    await page.getByRole('button', { name: /^Search/ }).click()
    return page
  }

  test(`${where}: a typed search names the project once over both tasks and memories`, async (t) => {
    const page = await search()
    t.after(() => page.close())
    await page.locator('dialog input').fill('ticket')
    await page.locator('dialog .row').filter({ hasText: 'p-5tb8e' }).waitFor()
    await page.locator('dialog .row').filter({ hasText: 't-x2k9d' }).waitFor()
    const heading = page.locator('dialog h2').filter({ hasText: 'harbour' })
    await heading.waitFor({ timeout: 3000 })
    assert.ok(await heading.evaluate((h) => h.scrollHeight <= h.clientHeight), 'the whole project name fits above the list')
    assert.equal(await page.locator('dialog .row').getByText('harbour', { exact: true }).count(), 0)
  })

  test(`${where}: a global memory in pasted text keeps its own place`, async (t) => {
    const page = await search()
    t.after(() => page.close())
    await paste(page, 'For p-5tb8e and p-fa4es see t-gr0up.\nRemember t-sh0rt too.')
    const rows = page.locator('dialog .row')
    await rows.nth(3).waitFor()
    assert.deepEqual(await rows.locator('.id').allTextContents(), ['p-5tb8e', 'p-fa4es', 't-gr0up', 't-sh0rt'])
    assert.deepEqual(await page.locator('dialog h2').allTextContents(), ['harbour'])
    assert.deepEqual(await rows.locator('.quiet').allTextContents(), ['global'])
    assert.match(await rows.nth(3).innerText(), /global/)
    assert.ok(await page.locator('dialog').evaluate((box) => box.scrollWidth <= box.clientWidth))
  })

  for (const typed of [true, false])
    test(`${where}: a second project comes late in ${typed ? 'a typed search' : 'pasted text'}`, async (t) => {
      const page = await search()
      t.after(() => page.close())
      const later = Promise.withResolvers<void>()
      const memory = { id: 't-l1ght', place: 'lighthouse', text: 'The keeper needs no ticket.' }
      await page.route(typed ? '**/api/search/memories?*' : '**/api/memory/t-l1ght', async (route) => {
        await later.promise
        await route.fulfill({ json: typed ? [memory] : { memory } })
      })
      if (typed) await page.locator('dialog input').fill('ticket')
      else await paste(page, 'On p-5tb8e\nsee also t-l1ght.')
      const rows = page.locator('dialog .row')
      // Until the text is looked up a row stands there that opens what it names.
      const task = rows.filter({ hasText: 'Sell a ticket in one step' })
      await task.waitFor()
      assert.match(await task.innerText(), /harbour/)
      later.resolve()
      await rows.filter({ hasText: 't-l1ght' }).waitFor()
      assert.match(await task.innerText(), /harbour/)
      assert.match(await rows.filter({ hasText: 't-l1ght' }).innerText(), /lighthouse/)
      assert.equal(await page.locator('dialog h2').filter({ hasText: /harbour|lighthouse/ }).count(), 0)
    })
}

const [sell, group] = ['pensum:harbour/p-5tb8e "Sell a ticket in one step"', 'pensum:harbour/p-fa4es "Fares for groups"']
const pastes: { what: string; text: string; ids: string[]; opens: RegExp; missed?: string }[] = [
  { what: 'an id', text: 'p-5tb8e', ids: ['p-5tb8e'], opens: /way=task:p-5tb8e$/ },
  { what: 'a copied reference', text: sell, ids: ['p-5tb8e'], opens: /way=task:p-5tb8e$/ },
  { what: 'a copied group', text: `pensum:harbour, 2 tasks:\n${sell}\n${group}`, ids: ['together', 'p-5tb8e', 'p-fa4es'], opens: /way=group:task[^~]*p-5tb8e[^~]*p-fa4es$/ },
  { what: 'a group with one that is not known', text: `pensum:harbour, 3 tasks:\n${sell}\npensum:harbour/p-zzzz9 "Gone"\n${group}`, ids: ['together', 'p-5tb8e', 'p-fa4es'], opens: /way=group:task[^~]*p-5tb8e[^~]*p-fa4es$/, missed: 'Not known here: pensum:harbour/p-zzzz9' },
  { what: 'a text of several lines', text: 'First p-fa4es is done.\nThen comes p-5tb8e.', ids: ['p-fa4es', 'p-5tb8e'], opens: /way=task:p-fa4es$/ },
]
for (const { what, text, ids, opens, missed } of pastes)
  for (const hand of ['keys', 'mouse', 'finger'])
    test(`${hand}: ${what} that is pasted is listed, and opens only when it is chosen`, async (t) => {
      const context = await site.browser.newContext(hand === 'finger' ? { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true } : { permissions: ['clipboard-read', 'clipboard-write'] })
      t.after(() => context.close())
      const page = await context.newPage()
      await page.goto(site.url + '#/start')
      await page.getByRole('button', { name: /^Search/ }).click()
      const was = page.url()
      if (hand === 'finger') await paste(page, text)
      else {
        await page.evaluate((text) => navigator.clipboard.writeText(text), text)
        await page.keyboard.press('ControlOrMeta+v')
      }
      const rows = page.locator('dialog .row')
      await rows.nth(ids.length - 1).filter({ hasText: ids.at(-1) }).waitFor()
      if (missed) await page.getByRole('alert').filter({ hasText: missed }).waitFor()
      // What the search finds beside it comes after it, and nothing stands there twice.
      await page.waitForLoadState('networkidle')
      const listed = await rows.locator('.id').allTextContents()
      assert.deepEqual(listed.slice(0, ids.length), ids)
      assert.equal(new Set(listed).size, listed.length, listed.join())
      if (ids[0] === 'together') assert.match(await rows.first().innerText(), /Open the 2 things this names/)
      assert.equal(await page.locator('dialog [aria-selected="true"] .id').textContent(), ids[0])
      assert.equal(page.url(), was)
      if (hand === 'keys') await page.keyboard.press('Enter')
      else if (hand === 'mouse') await rows.first().click()
      else await rows.first().tap()
      await page.waitForURL((url) => opens.test(decodeURIComponent(url.href)))
      await page.locator('dialog').waitFor({ state: 'detached' })
    })
