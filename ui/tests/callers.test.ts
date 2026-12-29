// What forma says of a function stands in the code view as it says it, and a search by syntax asks forma as well.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

test('a function has its callers with their lines, and each is a way in', async () => {
  const page = await site.open('#/code?pattern=price')
  const found = page.locator('.part a.row').first()
  assert.match(await found.innerText(), /^price\s+Lines 2 to 5\s+Called by 2$/)
  await found.click()
  const panel = page.locator('.panel')
  await panel.getByRole('heading', { name: 'Called by 2' }).waitFor()
  assert.match(await panel.innerText(), /Lines 2 to 5, called by 2/)
  const callers = panel.locator('a.who')
  const parts = (row: Element) => [...row.children].map((part) => part.textContent!.trim())
  assert.deepEqual([await callers.nth(0).evaluate(parts), await callers.nth(1).evaluate(parts)], [['refunds::give_back', 'line 4', 'src/refunds.rs:3-5'], ['tickets::sell', 'line 8', 'src/tickets.rs:7-9']])
  await callers.first().click()
  await page.waitForURL(/refunds\.rs(?:%23|#)give_back/)
  await page.close()
})

test('a search by syntax shows what forma finds', async () => {
  const page = await site.open('#/code?pattern=price(%24A)&lang=rust')
  await page.locator('.part a.row', { hasText: 'price' }).waitFor()
  assert.equal(await page.getByText('ast-grep').count(), 0, 'the command that was sent is no part of the answer')
  await page.close()
})
