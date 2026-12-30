// The machine and its agents are two cards, and neither is larger than its place, however many drives there are.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

const places = [['waiting', 0, 0, 3, 5], ['crew', 3, 0, 3, 12], ['queue', 6, 0, 3, 12], ['day', 0, 5, 3, 7], ['load', 9, 0, 3, 12]]
// The five cards that were ready before there was one more: a board saved with them stays as it is.
const saved = { id: 'd5', name: 'Saved before', cards: places.map(([source, x, y, w, h]) => ({ source, x, y, w, h })) }
const AGENTS = 9

test('Processors fits on one line on the 720 by 2560 board', async (t) => {
  const page = await site.browser.newPage({ viewport: { width: 720, height: 2560 }, hasTouch: true, colorScheme: 'dark' })
  t.after(() => page.close())
  await page.goto(site.url + '?app=1&private=1#/board')
  const label = await page.locator('.meters p', { hasText: 'Processors' }).evaluate(async (p) => {
    await document.fonts.ready
    const word = document.createRange()
    word.selectNodeContents(p.firstChild!)
    return { lines: word.getClientRects().length, fits: word.getBoundingClientRect().right <= p.getBoundingClientRect().right }
  })
  assert.deepEqual(label, { lines: 1, fits: true })
})

for (const [width, height] of [[2560, 720], [1920, 1080], [1080, 1920], [390, 844]]) for (const hasTouch of [false, true])
  test(`with 1, 5 and 10 drives every one is told within its card, at ${width} by ${height}${hasTouch ? ' by finger' : ''}`, async () => {
    const context = await site.browser.newContext({ viewport: { width, height }, hasTouch, reducedMotion: 'reduce' })
    try {
      const page = await context.newPage()
      await page.request.post(`${site.url}api/boards/change`, { data: { board: saved } })
      let names: string[] = []
      /** The names below each other begin at one place and the numbers end at one, also when they are other numbers. */
      const lines = () => page.locator('.disks').evaluate((all) => {
        const places = () => [...all.querySelectorAll('.disk')].map((disk) => {
          const number = document.createRange()
          number.selectNodeContents(disk.lastElementChild!)
          return [disk.firstElementChild!.getBoundingClientRect().left, number.getBoundingClientRect().right].map(Math.round)
        })
        const was = places()
        const ends = new Map<number, number>()
        for (const [left, right] of was) if ((ends.get(left) ?? right) !== right) return `not in line: ${was.join(' | ')}`
        else ends.set(left, right)
        const columns = getComputedStyle(all).gridTemplateColumns.split(' ').length
        if (ends.size !== Math.min(columns, was.length)) return `${ends.size} places in ${columns} columns`
        for (const other of ['100%', '<0.1%', '–', '7%']) {
          for (const disk of all.querySelectorAll('.disk')) disk.lastElementChild!.textContent = other
          if (String(places()) !== String(was)) return `moved by ${other}`
        }
        return 'in line'
      })
      await context.route('**/api/load', async (route) => {
        const load = await (await route.fetch()).json()
        const disks = names.map((name, n) => ({ name, busy: n === 1 ? 100 : n * 9, read: 0, written: 0 }))
        load.whole.disks = disks
        for (const point of load.hour) point.disks = Object.fromEntries(disks.map(({ name, busy }) => [name, busy]))
        load.agents = Array.from({ length: AGENTS }, (_, n) => ({ ...load.agents[0], agent: `0a1b2c3d-0000-4000-8000-0000000002${10 + n}`, cpu: 30 - 3 * n }))
        await route.fulfill({ json: load })
      })
      // Of a phone the ready board alone: twelve columns are not made for it.
      for (const view of width < 640 ? ['#/widget', '#/board'] : ['#/widget', '#/board', '#/widget/d5']) for (const long of [false, true]) for (const count of [1, 5, 10]) {
        // By letters as on Windows, and by names as long as Linux and a Mac give them.
        names = Array.from({ length: count }, (_, n) => (long && n === 2 ? 'Macintosh HD - Data' : long ? `nvme${n}n1` : `${'CDEFGHIJKL'[n]}:`))
        await page.goto('about:blank')
        await page.goto(site.url + view)
        await page.locator('.load .reading').first().waitFor()
        await page.locator('.load .graph svg').nth(3).waitFor()
        await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))
        const says = `${view} with ${count}${long ? ' of long names' : ''}`
        const seen = await page.locator('.load .content').evaluate((content) => {
          const box = content.getBoundingClientRect()
          const within = (one: Element) => { const { left, right, top, bottom, width, height } = one.getBoundingClientRect(); return !!width && !!height && left >= box.left && right <= box.right + 1 && top >= box.top - 1 && bottom <= box.bottom + 1 }
          const disks = [...content.querySelectorAll('.disk')]
          return {
            higher: content.scrollHeight - content.clientHeight, wider: content.scrollWidth - content.clientWidth,
            values: disks.filter(within).map((disk) => disk.lastChild!.textContent!.trim()),
            rows: [...content.querySelectorAll('.reading p, .graph')].filter((one) => !within(one)).length,
            agents: content.querySelectorAll('.hold').length,
            cut: [...content.querySelectorAll('.disk > *')].filter((one) => one.scrollWidth > one.clientWidth).map((one) => one.textContent),
          }
        })
        const values = names.map((name, n) => [name, n === 1 ? '100%' : `${n * 9}%`]).sort(([a], [b]) => (a < b ? -1 : 1)).map(([, value]) => value)
        assert.deepEqual(seen, { higher: 0, wider: 0, values, rows: 0, agents: 0, cut: width < 640 && long && count === 10 ? ['Macintosh HD - Data'] : [] }, says)
        assert.equal(await lines(), 'in line', says)
        const sources = await page.locator('.tile').evaluateAll((all) => all.map((one) => one.getAttribute('data-glide')))
        if (view.endsWith('/d5')) {
          assert.deepEqual(sources, places.map(([source]) => source))
          assert.deepEqual((await (await page.request.get(`${site.url}api/boards`)).json()).boards.find(({ id }: { id: string }) => id === 'd5').cards, saved.cards)
          continue
        }
        assert.deepEqual(sources, [...places.map(([source]) => source), 'list:loaded'])
        const agents = await page.locator('.loaded .content').evaluate((content) => {
          const end = content.getBoundingClientRect().bottom + 1
          return [...content.querySelectorAll('.share')].filter((row) => row.getBoundingClientRect().bottom <= end).map((row) => row.querySelector('.value')!.textContent)
        })
        assert.ok(agents.length > 1, `${says}: ${agents}`)
        assert.deepEqual(agents.slice(0, AGENTS), Array.from({ length: Math.min(agents.length, AGENTS) }, (_, n) => `${30 - 3 * n}%`), 'the one that uses the most first')
        assert.equal(await page.locator('.loaded h2').innerText(), 'Agent utilisation')
      }
    } finally {
      await context.close()
    }
  })
