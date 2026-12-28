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
      const task = rows.filter({ hasText: 'p-5tb8e' })
      await task.waitFor()
      assert.match(await task.innerText(), /harbour/)
      later.resolve()
      await rows.filter({ hasText: 't-l1ght' }).waitFor()
      assert.match(await task.innerText(), /harbour/)
      assert.match(await rows.filter({ hasText: 't-l1ght' }).innerText(), /lighthouse/)
      assert.equal(await page.locator('dialog h2').filter({ hasText: /harbour|lighthouse/ }).count(), 0)
    })
}
