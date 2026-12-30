// The order graph on a wide screen and the graphs on a phone, with the chosen thing in a sheet from below.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser, type Page } from 'playwright-core'
import { pagesNow } from './pages.ts'
import { items, still, STILL } from './still.ts'

let browser: Browser
let dist: string
before(async () => {
  dist = await pagesNow('graph')
  browser = await chromium.launch({ channel: 'chrome', headless: true })
})
after(() => browser?.close())

const open = items.filter(({ state }) => !['completed', 'closed'].includes(state))
const followers = (id: string) => open.filter((item) => item.needs.includes(id))
const hub = open.toSorted((a, b) => followers(b.id).length - followers(a.id).length)[0]

test('less room for the graph under the pointer is not news', async () => {
  const { page, go, close } = await still(browser, dist, { viewport: { width: 1280, height: 660 } }, 'dark')
  try {
    await go(STILL.graph)
    const graph = page.getByRole('application')
    const before = (await graph.boundingBox())!
    await graph.hover({ position: { x: 60, y: 70 } })
    await page.evaluate(id => location.hash += '&way=task:' + id, hub.id)
    await page.getByLabel('The chosen task').waitFor()
    await page.waitForFunction(h => document.querySelector('[role=application]')!.getBoundingClientRect().height < h, before.height)
    await page.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))))
    assert.equal(await page.locator('.graph .fresh').innerText(), '')
  } finally {
    await close()
  }
})

for (const [width, height] of [[1920, 950], [390, 844]]) {
  test(`${width} by ${height}: changing the root keeps the chosen task and remembers the choice`, async () => {
    const phone = width === 390
    const { page, go, close, wrong } = await still(browser, dist, { viewport: { width, height }, isMobile: phone, hasTouch: phone }, 'dark')
    const menu = page.getByRole('button', { name: 'Parts of Graph' })
    const first = page.getByRole('button', { name: phone ? 'Root at top' : 'Root on left' })
    const last = page.getByRole('button', { name: phone ? 'Root at bottom' : 'Root on right' })
    try {
      await go(`${STILL.graph}&way=task:${hub.id}`)
      if (phone) await menu.tap()
      assert.equal(await first.getAttribute('aria-pressed'), 'true')
      await last.click()
      await page.getByText('leads to its epic').waitFor()
      assert.ok(page.url().endsWith(`way=task:${hub.id}`))
      await page.reload()
      if (phone) await menu.tap()
      assert.equal(await last.getAttribute('aria-pressed'), 'true')
      await first.click()
      await page.getByText('from its epic').waitFor()
      await go(STILL['graph of epics'])
      assert.equal(await page.getByRole('group', { name: 'Root epic' }).count(), 0)
      assert.deepEqual(wrong, [])
    } finally {
      await close()
    }
  })
}

test('two chains start at the harbour root without changing the counts, filters or longest chain', async () => {
  const { page, go, close, wrong } = await still(browser, dist, { viewport: { width: 1920, height: 950 } }, 'light')
  try {
    // Two of the harbour's epics, one inside the other, with two pairs of tasks and one alone.
    const [root, pier] = open.filter((item) => item.kind === 'epic')
    const work = open.filter((item) => item.kind === 'task').slice(0, 5).map((item, n, all) => {
      const needs = n % 2 ? [all[n - 1].id] : []
      return { ...item, place: n < 2 ? pier.id : root.id, state: 'open', needs, waits: needs }
    })
    await page.route('**/api/tasks*', (route) => route.fulfill({ json: {
      ready: true, away: null, since: null, projects: ['harbour'], held_by_all: {}, unread: 0, items: [root, { ...pier, place: root.id }, ...work],
    } }))
    const graph = (nodes: number, links: number) => page.getByRole('application', { name: new RegExp(`Graph of ${nodes} things and ${links} links`) }).waitFor()
    await go(STILL.graph)
    await graph(6, 5)
    await page.getByText('from its epic').waitFor()
    await page.getByText('6 items shown, 2 links + 3 epic links').waitFor()
    const alone = page.getByRole('button', { name: /Not linked\s*3/ })
    await alone.click()
    await graph(7, 6)
    await page.goBack()
    await graph(6, 5)
    await page.getByRole('button', { name: /^Blocked/ }).click()
    await graph(1, 0)
    await page.goBack()
    await graph(6, 5)
    await go(`${STILL.graph}&way=task:${work[0].id}`)
    await page.getByRole('button', { name: 'Only what hangs on the chosen one' }).click()
    await graph(2, 1)
    await page.getByRole('button', { name: 'Longest chain left, 2 steps' }).click()
    await page.getByText('step 1 of 2').waitFor()
    assert.deepEqual(wrong, [])
  } finally {
    await close()
  }
})

for (const [length, long] of [['long', true], ['short', false]] as const)
  for (const width of [1010, 1280])
    test(`${width} wide: each step of a ${length} chain is travelled to, until it can be read`, async () => {
      const { page, go, close, wrong } = await still(browser, dist, { viewport: { width, height: 800 } }, 'dark')
      try {
        // A short one is seen whole and readable before the first step, and has less room once the panel is open.
        const next = followers(hub.id).filter((item) => item.kind !== 'epic').slice(0, 2)
        if (!long) await page.route('**/api/tasks', async (route) => route.fulfill({ json: { ready: true, away: null, since: null, projects: ['harbour'], held_by_all: {}, unread: 0, items: [hub, ...next].map((item) => ({ ...item, place: null, needs: item === hub ? [] : [hub.id] })) } }))
        await page.addInitScript(() => {
          const { roundRect } = CanvasRenderingContext2D.prototype
          CanvasRenderingContext2D.prototype.roundRect = function (x, y, w, h, r) {
            if (h === 62) Object.assign(window, { size: this.getTransform().a })
            return roundRect.call(this, x, y, w, h, r)
          }
        })
        await go(STILL.graph)
        await page.getByRole('button', { name: /^Longest chain left/ }).click()
        for (const name of ['First step', 'Next step']) {
          await page.getByRole('button', { name, exact: true }).click()
          await page.locator('.panel').waitFor()
          await page.waitForTimeout(500)
          const size = await page.evaluate(() => (window as unknown as { size: number }).size)
          assert.ok(size > 0.6, `${name}: a box is drawn at ${size} of its size`)
        }
        assert.deepEqual(wrong, [])
      } finally {
        await close()
      }
    })

test('in the graph of the order an epic is as large as any other item', async () => {
  const { page, go, close, wrong } = await still(browser, dist, { viewport: { width: 1920, height: 950 } }, 'light')
  try {
    // The nodes are painted: what is noted is the size of each, and the kind that is written in it.
    await page.addInitScript(() => {
      const [sizes, kinds] = [new Set<string>(), new Set<string>()]
      const { roundRect, fillText } = CanvasRenderingContext2D.prototype
      Object.assign(window, { painted: () => ({ sizes: [...sizes], kinds: [...kinds] }) })
      CanvasRenderingContext2D.prototype.roundRect = function (x, y, w, h, r) {
        if (r === 10 && h === 62) sizes.add(`${w} by ${h}`)
        return roundRect.call(this, x, y, w, h, r)
      }
      CanvasRenderingContext2D.prototype.fillText = function (text, x, y) {
        const kind = text.match(/^p-\S+ {2}(\w+)/)?.[1]
        if (kind) kinds.add(kind)
        return fillText.call(this, text, x, y)
      }
    })
    const epic = open.find((item) => item.kind === 'epic' && open.some((other) => other.place === item.id))!
    await go(`${STILL.graph}&way=task:${epic.id}`)
    await page.waitForTimeout(800)
    const { sizes, kinds } = await page.evaluate(() => (window as unknown as { painted: () => { sizes: string[]; kinds: string[] } }).painted())
    assert.ok(kinds.includes('Epic') && kinds.includes('Task'), `${kinds}`)
    assert.deepEqual(sizes, ['220 by 62'])
    assert.deepEqual(wrong, [])
  } finally {
    await close()
  }
})

for (const [width, height] of [[390, 844], [360, 740], [844, 390]]) {
  const on = (name: string, address: string, look: (page: Page) => Promise<void>) =>
    test(`${width} by ${height}: ${name}`, async () => {
      const { page, wrong, go, close } = await still(browser, dist, { viewport: { width, height }, isMobile: true, hasTouch: true }, 'dark')
      try {
        await go(address)
        await look(page)
        assert.deepEqual(wrong, [])
      } finally {
        await close()
      }
    })
  const sheet = (page: Page) => page.getByLabel('The chosen one')

  on('the chosen task leads to its epic and back without following a dependency', `${STILL.graph}&way=task:${hub.id}`, async (page) => {
    const epic = items.find((item) => item.id === hub.place)!
    await sheet(page).getByText('Stands in 1').waitFor()
    await sheet(page).getByRole('button', { name: epic.title }).tap()
    await sheet(page).getByRole('heading', { name: epic.title }).waitFor()
    await sheet(page).getByText('Nothing blocks it, and it blocks nothing.').waitFor()
    assert.ok(page.url().endsWith(`way=task:${epic.id}`))
    await page.goBack()
    await sheet(page).getByRole('heading', { name: hub.title }).waitFor()
    await page.goForward()
    await sheet(page).getByRole('heading', { name: epic.title }).waitFor()
  })

  on('the twentieth follower is reached by the sheet, and the way back leads to where one was', `${STILL.graph}&way=task:${hub.id}`, async (page) => {
    assert.ok(followers(hub.id).length > 30)
    const rows = sheet(page).locator('.row', { hasText: followers(hub.id)[19].title })
    await rows.first().scrollIntoViewIfNeeded()
    await rows.first().tap()
    await page.waitForFunction((hub) => !location.hash.endsWith(hub), hub.id)
    assert.ok(followers(hub.id).some(({ id }) => page.url().endsWith(`way=task:${id}`)))
    await page.goBack()
    assert.ok(page.url().endsWith(`way=task:${hub.id}`))
    await sheet(page).getByText(hub.title).waitFor()
  })

  on('a button of the sheet opens the whole, and another one closes it', `${STILL.graph}&way=task:${hub.id}`, async (page) => {
    await sheet(page).getByRole('button', { name: 'Open' }).tap()
    await page.locator('.panel').waitFor()
    await page.goBack()
    await page.locator('.panel').waitFor({ state: 'detached' })
    await sheet(page).getByRole('button', { name: 'Close' }).tap()
    await sheet(page).waitFor({ state: 'detached' })
  })

  on('among the objects a thing that is tapped in the sheet opens its own links', `${STILL.objects}&way=${STILL.objects.split('from=')[1]}`, async (page) => {
    await sheet(page).getByText('It belongs to').waitFor()
    const epic = sheet(page).locator('.row').first()
    const name = (await epic.innerText()).trim()
    await epic.tap()
    await sheet(page).getByRole('heading', { name }).waitFor()
    await sheet(page).getByText('What belongs to it').waitFor()
    assert.match(page.url(), /open=task/)
  })
}

test('the small map has the states that are told after the graph was laid out', async () => {
  const map = async (late: boolean) => {
    const { page, go, close } = await still(browser, dist, { viewport: { width: 1366, height: 900 } }, 'dark')
    try {
      if (late) await page.route('**/api/agents*', async (route) => (await new Promise((done) => setTimeout(done, 1200)), route.fallback()))
      await go(STILL.objects)
      await page.waitForTimeout(1500)
      return await page.locator('canvas.map').evaluate((canvas: HTMLCanvasElement) => canvas.toDataURL())
    } finally {
      await close()
    }
  }
  assert.ok((await map(true)) === (await map(false)), 'the same picture, whichever came first')
})
