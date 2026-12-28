// The same model on the token chart, in the calls and in both pictures of who asked what.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

for (const [width, height] of [[1920, 950], [390, 844]])
  test(`a model includes all its variants at ${width}`, async (t) => {
    const phone = width === 390
    const context = await site.browser.newContext({ viewport: { width, height }, isMobile: phone, hasTouch: phone })
    t.after(() => context.close())
    const page = await context.newPage()
    await page.goto(site.url + '#/usage')
    const models = page.locator('section.card').filter({ hasText: 'By model' })
    const names = models.locator('.share .lines')
    await names.first().waitFor()
    const all = await names.allTextContents()
    const model = 'gemini-4-helium'
    assert.deepEqual(all.slice(all.indexOf(model), all.indexOf(model) + 4), [model, 'Orchestrator', 'Gemini Helium (Medium)', 'Gemini Helium (High)'])
    if (phone) {
      const fit = await models.locator('.share').evaluateAll((rows) => rows.every((row) =>
        row.getBoundingClientRect().height >= 44 && [...row.querySelectorAll('.lines, .value, .small')].every((el) => parseFloat(getComputedStyle(el).fontSize) >= 14)))
      assert.ok(fit)
    }
    const choose = models.getByRole('button', { name: /gemini-4-helium/ })
    await choose.click()
    await page.locator('section.tokens').getByText('4', { exact: true }).waitFor()
    assert.equal(await choose.getAttribute('aria-pressed'), 'true')
    await models.getByRole('link', { name: 'History' }).click()
    await page.waitForURL(/#\/history\?.*model=gemini-4-helium/)
    await page.locator('.call').first().waitFor()
    assert.equal(await page.locator('.call').count(), 3)
    await page.goto(site.url + '#/start')
    const one = page.locator(phone ? '.asked .name' : '.asked a').filter({ hasText: model })
    await one.waitFor()
    assert.equal(await one.count(), 1)
    if (phone) {
      await page.locator('.asked').evaluate((card) => card.scrollIntoView({ block: 'start', behavior: 'instant' }))
      await one.locator('text').tap()
      await one.locator('text').tap()
    } else await one.click()
    await page.waitForURL(/#\/history\?.*model=gemini-4-helium/)
  })
