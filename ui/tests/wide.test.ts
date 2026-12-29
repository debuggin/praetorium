// What is done for phones changes nothing on wide screens: every page is compared, picture against picture, with the pages
// of the commit it is to come on top of, on data that stands still. PRAETORIUM_BEFORE names another commit than main; the
// pictures of what differs are kept in the folder that is named.
import assert from 'node:assert/strict'
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { after, before, test } from 'node:test'
import { chromium, type Browser, type Page } from 'playwright-core'
import { git, kept, pagesNow, pagesOf } from './pages.ts'
import { items, still, STILL } from './still.ts'

const commit = git('rev-parse', process.env.PRAETORIUM_BEFORE ?? git('merge-base', 'HEAD', 'main').toString().trim()).toString().trim()

/** How many points of two pictures are of another colour. The same letter is drawn a few steps lighter or darker from one
    time to the next, which nobody sees. */
const points = (page: Page, was: Buffer, is: Buffer) =>
  page.evaluate(async (both) => {
    const [a, b] = await Promise.all(both.map(async (text) => {
      const picture = await createImageBitmap(new Blob([Uint8Array.from(atob(text), (letter) => letter.charCodeAt(0))]))
      const c = new OffscreenCanvas(picture.width, picture.height).getContext('2d')!
      c.drawImage(picture, 0, 0)
      return c.getImageData(0, 0, picture.width, picture.height).data
    }))
    let count = 0
    for (let n = 0; n < a.length; n += 4) if ([0, 1, 2].some((k) => Math.abs(a[n + k] - b[n + k]) > 24)) count++
    return count
  }, [was.toString('base64'), is.toString('base64')])

// Older pages counted a task that was closed as not needed among the finished ones. With none closed both count the same.
if (!git('show', `${commit}:./src/lib/progress.ts`).toString().includes('function parted'))
  for (const item of items) Object.assign(item, JSON.parse(JSON.stringify(item).replaceAll('"closed"', '"completed"')))

let browser: Browser
let dists: string[]
before(async () => {
  dists = [await pagesOf(commit), await pagesNow('wide')]
  // Drawn by the graphics card the same line comes out in two ways, now and then: of the same page, with the same svg.
  browser = await chromium.launch({ channel: 'chrome', headless: true, args: ['--disable-gpu-rasterization', '--disable-gpu', '--num-raster-threads=1', '--disable-partial-raster'] })
})
after(() => browser?.close())

for (const [width, height] of [[1920, 950], [1366, 700], [820, 1180]])
  for (const theme of ['dark', 'light'] as const)
    test(`${width} by ${height}, ${theme}: as before`, async () => {
      const both = await Promise.all(dists.map((dist) => still(browser, dist, { viewport: { width, height } }, theme)))
      const differ: string[] = []
      try {
        for (const [name, address] of Object.entries(STILL)) {
          await Promise.all(both.map(({ go }) => go(address)))
          // Landing predates the Boards entry. Compare everything else in the same places.
          const link = 'nav a.way[href="#/board"]'
          if (!(await both[0].page.locator(link).count()) && await both[1].page.locator(link).count())
            await both[1].page.addStyleTag({ content: link + ' { display: none }' })
          // Tasks can be narrowed to those of today, below what was there.
          const groups = both.map(({ page }) => page.locator('aside h2', { hasText: /^Today$/ }))
          if (!(await groups[0].count()) && await groups[1].count())
            await groups[1].evaluate((name) => [name, name.nextElementSibling as HTMLElement].forEach((one) => (one.style.display = 'none')))
          // The kinds, and what was done today, began in lower case.
          await both[0].page.locator('aside .part .lines', { hasText: /^(epic|bug|task|research|finished|opened)$/ })
            .evaluateAll((names) => { for (const name of names) name.textContent = name.textContent![0].toUpperCase() + name.textContent!.slice(1) })
          // Each choice there has an entry for all now.
          const all = both.map(({ page }) => page.locator('aside .part', { hasText: /^\s*(All kinds|Off)/ }))
          if (!(await all[0].count())) await all[1].evaluateAll((entries) => entries.forEach((one) => ((one as HTMLElement).style.display = 'none')))
          // The card of the agents that load the machine had another name.
          await both[0].page.locator('h2').evaluateAll((all) => { for (const one of all) if (one.textContent === 'Who loads this machine') one.textContent = 'Agent utilisation' })
          const [was, is] = await Promise.all(both.map(({ page }) => page.screenshot()))
          const count = was.equals(is) ? 0 : await points(both[0].page, was, is)
          if (!count) continue
          const at = join(kept, `${name.replace(/\W+/g, '-')}-${width}-${theme}`)
          writeFileSync(`${at}-was.png`, was), writeFileSync(`${at}-is.png`, is)
          differ.push(`${name}: ${count} points, ${at}`)
        }
        assert.deepEqual(differ, [])
        assert.deepEqual(both.flatMap(({ wrong }) => wrong), [])
      } finally {
        await Promise.all(both.map(({ close }) => close()))
      }
    })
