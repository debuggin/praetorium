// A red cross is a real failure. A call that was refused or not run is a dull point, and named so in words.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

for (const [name, width] of [['wide', 1500], ['a phone', 390]] as const)
  for (const theme of ['dark', 'light'] as const)
    test(`${name}, ${theme}: the list, the strip, the filter and an opened call say it`, async () => {
      const page = await site.browser.newPage({ viewport: { width, height: 900 }, colorScheme: theme, reducedMotion: 'reduce', hasTouch: width < 500 })
      try {
        await page.goto(`${site.url}#/history`)
        const row = (text: string) => page.locator('a.call', { hasText: text })
        await row('claim').first().waitFor()
        const [dull, red] = await page.evaluate(() =>
          ['dull', 'red'].map((name) => {
            const i = document.body.appendChild(document.createElement('i'))
            i.style.color = `var(--${name})`
            return getComputedStyle(i).color
          }),
        )
        const glyph = (at: ReturnType<typeof row>) => at.locator('svg').first().evaluate((svg) => [getComputedStyle(svg).color, svg.querySelector('path') ? 'cross' : 'point'])
        const refused = row('claim').filter({ hasText: 'refused' })
        const skipped = row('comment').filter({ hasText: 'not run' })
        assert.deepEqual([await refused.count(), await skipped.count()], [1, 1])
        assert.deepEqual(await glyph(refused), [dull, 'point'])
        assert.deepEqual(await glyph(skipped), [dull, 'point'])
        for (const failed of await row('recall').filter({ has: page.locator('svg path') }).all()) assert.deepEqual(await glyph(failed), [red, 'cross'])

        const chips = page.locator('.states button')
        const told = async () => Object.fromEntries((await chips.allTextContents()).map((text) => text.trim().match(/^(.*?)\s*(\d+)$/)!.slice(1)))
        const { Refused: no, 'Not run': not, Failed: failed, 'Not told': untold } = await told()
        assert.deepEqual([no, not, failed, untold], ['1', '1', '2', undefined])

        if (width > 500) {
          const pensum = page.locator('.loom g').first()
          assert.equal(await pensum.locator('path.dull').evaluate((path) => path.getAttribute('d')!.match(/M/g)!.length), 2)
          assert.equal(await page.locator('.loom path[stroke="var(--red)"]').count(), 2)
        }
        await refused.click()
        await page.locator('.chip', { hasText: 'refused' }).waitFor()
        await page.goBack()
        await chips.filter({ hasText: 'refused' }).click()
        await refused.waitFor({ state: 'detached' })
        assert.equal(await skipped.count(), 1)
      } finally {
        await page.close()
      }
    })
