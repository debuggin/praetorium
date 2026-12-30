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
const has = (file: string, text: string) => git('show', `${commit}:./src/lib/${file}`).toString().includes(text)
/** Older pages had other words for the states of tasks and agents, and the closed tasks in the column of the finished ones. */
const reworded = !has('heat.ts', "word: 'Assigned'")
const separate = !git('show', `${commit}:./src/look.css`).toString().includes('.choices {')
const oldSide = !git('show', `${commit}:./src/look.css`).toString().includes('--side-width:')
const oldFields = !has('heat.ts', "icon: 'hourglass'")
const oldPace = has('progress.ts', 'AT_ONCE')
if (reworded || !has('progress.ts', 'function parted'))
  for (const item of items) Object.assign(item, JSON.parse(JSON.stringify(item).replaceAll('"closed"', '"completed"')))

/** The words of a page, element by element in the order in which they stand. */
type Said = { tag: string; own: string[] }[]
const worded = (page: Page) => page.evaluate(() => [...document.body.querySelectorAll('*')].flatMap((one) => {
  const own = [...one.childNodes].flatMap((node) => (node.nodeType === Node.TEXT_NODE && node.textContent!.trim() ? [node.textContent!] : []))
  return own.length && !one.closest('script, style') ? [{ tag: one.tagName, own }] : []
}))
/** Puts the words of now into the page of then, so that all but the words is compared. Where a number is another one, or an
    element, nothing is put, and the pictures differ. */
const reword = (page: Page, said: Said) => page.evaluate((said) => {
  const all = [...document.body.querySelectorAll('*')].flatMap((one) => {
    const own = [...one.childNodes].filter((node) => node.nodeType === Node.TEXT_NODE && node.textContent!.trim())
    return own.length && !one.closest('script, style') ? [{ one, own }] : []
  })
  if (all.length !== said.length || all.some(({ one }, n) => one.tagName !== said[n].tag)) return
  const numbers = (text: string) => text.replace(/\D+/g, ' ').trim()
  all.forEach(({ own }, n) => {
    const words = said[n].own
    if (numbers(own.map((node) => node.textContent).join(' ')) !== numbers(words.join(' '))) return
    own.forEach((node, k) => {
      const now = own.length === words.length ? words[k] : k ? '' : words.join('')
      // To write the same again would have the whole page laid out anew.
      if (node.textContent !== now) node.textContent = now
    })
  })
}, said)

let browser: Browser
let dists: string[]
before(async () => {
  // Both the canvas and SVG draw the old marks when no task icon is specified.
  dists = [await pagesOf(commit), await pagesNow('wide', oldFields ? [{
    name: 'before-task-icons', enforce: 'pre',
    transform(source, id) {
      if (id.endsWith('/lib/heat.ts')) return source.replace(/, icon: '[^']+'/g, '')
    },
  }] : [])]
  // Drawn by the graphics card the same line comes out in two ways, now and then: of the same page, with the same svg.
  browser = await chromium.launch({ channel: 'chrome', headless: true, args: ['--disable-gpu-rasterization', '--disable-gpu', '--num-raster-threads=1', '--disable-partial-raster'] })
})
after(() => browser?.close())

for (const [width, height] of [[1920, 950], [1366, 700], [820, 1180]])
  for (const theme of ['dark', 'light'] as const)
    test(`${width} by ${height}, ${theme}: as before`, async () => {
      const both = await Promise.all(dists.map((dist) => still(browser, dist, { viewport: { width, height } }, theme)))
      // The docked width and single-line names have their own tests. Compare the rest at the former layout.
      if (oldSide) await both[1].page.addInitScript(() => {
        document.addEventListener('readystatechange', () => {
          const style = document.createElement('style')
          style.textContent = `
            :root { --side-width: 232px }
            #app aside.scroll .part > .lines { display: -webkit-box; white-space: normal; text-overflow: clip }
          `
          document.head.append(style)
        }, { once: true })
      })
      // Field and legend geometry has its own tests. Give both pages the same layout
      // before the graphs fit themselves and compare all surrounding pixels.
      if (oldFields) for (const { page } of both) await page.addInitScript(() => {
        document.addEventListener('readystatechange', () => {
          const style = document.createElement('style')
          style.textContent = `
            #app .command { height: 40px; visibility: hidden }
            #app :is(input, select).field { visibility: hidden; height: 32px; width: 180px; max-width: 100%; flex: none }
            #app .find.field { width: 100% }
            #app .days { width: 90px; height: 26px; visibility: hidden }
            #app .key :is(.choices, .choice-strip) { display: contents }
            #app .key button { display: flex }
            #app .states button { display: flex; height: 28px; padding: 0 12px 0 8px }
            #app .states b { width: auto }
            #app .bar :is(.pill.tight, .pin, .copy) { height: 26px }
          `
          document.head.append(style)
        }, { once: true })
      })
      // Before groups had one width, each button took its own. Put just that layout back
      // before the graphs fit themselves. Compare every pixel, including the buttons.
      if (separate) await both[1].page.addInitScript(() => {
        document.addEventListener('readystatechange', () => {
          const style = document.createElement('style')
          style.textContent = `
            #app .choices, #app .choice-strip:not(.states) { display: contents }
            #app .states { display: flex; flex-wrap: wrap; gap: 6px; overflow: visible }
            #app .states button { padding: 0 12px 0 8px }
            #app .states b { width: auto }
            #app .choices button { display: inline-flex }
          `
          document.head.append(style)
        }, { once: true })
      })
      // What is written in a drawing cannot be put right afterwards.
      if (reworded) for (const { page } of both) await page.addInitScript(() => {
        const drawing = CanvasRenderingContext2D.prototype
        drawing.fillText = () => {}
        drawing.measureText = (text: string) => ({ width: 6 * text.replace('claimed by', 'Assigned to').length }) as TextMetrics
      })
      const differ: string[] = []
      try {
        for (const [name, address] of Object.entries(STILL)) {
          await Promise.all(both.map(({ go }) => go(address)))
          // Before Opened had a line, Start showed only Finished. Compare the card's frame and
          // everything around it across that change. today.test.ts checks the numbers and curves.
          if (oldPace && name === 'start') for (const { page } of both)
            await page.addStyleTag({ content: '.stand:has(.today) > .big, .today { visibility: hidden }' })
          if (oldPace && name === 'progress') {
            const note = '.page > .note'
            await both[0].page.locator(note).evaluate((el, text) => el.textContent = text, await both[1].page.locator(note).textContent())
          }
          // Older search boxes drew Ctrl K in one pill. Keep its space and compare the rest of the header.
          if (await both[0].page.locator('.command > kbd').count() && await both[1].page.locator('.command .keys').count())
            await Promise.all(both.map(({ page }) => page.addStyleTag({ content: '.command kbd { visibility: hidden }' })))
          // The old page named the Windows key on Macs too. Compare both with the Mac label.
          await both[0].page.locator('.command .keys kbd').evaluateAll(keys => {
            if (navigator.platform.startsWith('Mac') && keys[0]?.textContent === 'Ctrl') keys[0].textContent = 'Cmd'
          })
          // Token totals used to share a text node with their labels.
          if (separate) await both[1].page.locator('.key button .value').evaluateAll((values) => {
            for (const value of values) {
              value.previousElementSibling!.textContent += ' ' + value.textContent
              value.remove()
            }
          })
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
          // Compare the cards with the same titles, including the time span on Start.
          if (name === 'start') assert.equal(await both[1].page.locator('.asked h2').textContent(), 'Who asked what, in the last 24 hours')
          await both[0].page.locator('h2').evaluateAll((all) => {
            for (const one of all) {
              if (one.textContent === 'Who loads this machine') one.textContent = 'Agent utilisation'
              if (one.textContent === 'Who asked what, the last 24 hours') one.textContent = 'Who asked what, in the last 24 hours'
            }
          })
          if (reworded) {
            // None is closed here, so the state that is new is empty.
            await both[1].page.evaluate(() => {
              // What was put out of sight above is not among the words of then.
              document.querySelectorAll('aside [style*="display: none"]').forEach((one) => one.remove())
              const board = document.querySelector<HTMLElement>('.board:has(> .column:nth-child(5))')
              if (location.hash.startsWith('#/tasks')) document.querySelector('.states button:nth-child(5)')?.remove()
              board?.lastElementChild!.remove()
              board?.style.setProperty('--columns', '4')
            })
            await reword(both[0].page, await worded(both[1].page))
            // A graph was fitted into the room that the words of then had left.
            await Promise.all(both.map(async ({ page }) => {
              const all = page.getByRole('button', { name: 'Show all', exact: true })
              if (!(await all.count())) return
              await all.click()
              await page.waitForTimeout(300)
            }))
          }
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
