// What a page asks for first, and the stream of news. An ask that is sent before the stream is open is answered here as by
// a server that has only just started, and all that changes until the stream is open is told to nobody.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => {
  site = await praetorium()
  // The tests below keep the news from their pages, so the server itself must have told what it had to tell at its start.
  const page = await site.open('#/board')
  await page.locator('.waiting .blocked').waitFor()
  await page.close()
})
after(() => site?.stop())

const EARLY = 'before-the-news'
/** Opens a page that marks what it asks for before its stream is open, and that is told no news after that either. */
async function opened(address: string, prepare: (page: Page) => Promise<unknown> = async () => {}) {
  const page = await site.browser.newPage({ viewport: { width: 2560, height: 900 }, reducedMotion: 'reduce' })
  page.setDefaultTimeout(5000)
  await page.addInitScript((early) => {
    let open = false
    window.EventSource = class extends EventSource {
      constructor(url: string | URL) {
        super(url)
        this.addEventListener('open', () => (open = true))
      }
      set onmessage(_: unknown) {}
    } as typeof EventSource
    const real = window.fetch
    window.fetch = (what, how) => real(what, open ? how : { ...how, headers: { ...how?.headers, [early]: 'yes' } })
  }, EARLY)
  const asked: { path: string; early: boolean }[] = []
  page.on('request', (request) => {
    const { pathname, search } = new URL(request.url())
    if (pathname.startsWith('/api/') && pathname !== '/api/news') asked.push({ path: pathname.slice(5) + search, early: EARLY in request.headers() })
  })
  await prepare(page)
  await page.goto(site.url + address)
  return { page, asked }
}
const seen = (page: Page, hidden: boolean) => page.evaluate((hidden) => {
  Object.defineProperty(document, 'hidden', { configurable: true, value: hidden })
  document.dispatchEvent(new Event('visibilitychange'))
}, hidden)

test('a page that is opened while the server starts shows what was told before its stream was open', async () => {
  const nothing: Record<string, unknown> = {
    agents: { live: [], homes: [], ended: [], total: 0 },
    claims: [],
    tasks: { ready: false, away: null, since: null, projects: [], held_by_all: {}, items: [], unread: 0 },
  }
  const { page } = await opened('#/board', (page) => page.route(/\/api\/(agents|claims|tasks)\b/, (route) => {
    const early = EARLY in route.request().headers()
    return early ? route.fulfill({ json: nothing[new URL(route.request().url()).pathname.slice(5)] }) : route.continue()
  }))
  try {
    await page.locator('.waiting .blocked').waitFor()
  } catch (e) {
    throw new Error(`The card says: ${await page.locator('.waiting').innerText()}`, { cause: e })
  } finally {
    await page.close()
  }
})

for (const view of ['start', 'agents', 'history', 'tasks', 'graph', 'progress', 'objects', 'memories', 'code?pattern=price', 'usage', 'board', 'card/loaded'])
  test(`${view} asks for nothing before the stream is open, and for everything once`, async () => {
    const all = ['state', 'tasks', 'memories', 'roots', 'plugins', 'claims', 'agents?live=true', 'strip?hours=2160']
    const { page, asked } = await opened(`#/${view}`)
    try {
      // Requests can start during navigation. A resource timing entry waits for the reply and may be for a different query.
      const sent = () => all.every((path) => asked.some((one) => one.path === path))
      if (!sent()) await page.waitForRequest(sent)
      await page.locator('main .place > *').first().waitFor()
      assert.deepEqual(asked.filter(({ early }) => early).map(({ path }) => path), [])
      assert.deepEqual(all.map((path) => [path, asked.filter((one) => one.path === path).length]), all.map((path) => [path, 1]))
    } finally {
      await page.close()
    }
  })

test('a page that is seen again asks also for the code and the ended agents that it shows', async () => {
  let more = false
  const { page } = await opened('#/code?pattern=price', (page) => page.route(/\/api\/(code|agents)\b/, async (route) => {
    const answer = await (await route.fetch()).json()
    if (more && answer.files) answer.files[0].path = 'src/crossings.rs'
    if (more && answer.ended?.length) answer.ended[0] = { ...answer.ended[0], id: 'new', name: 'Counted the gulls' }
    await route.fulfill({ json: answer })
  }))
  try {
    await page.getByText('tickets.rs').first().waitFor()
    await seen(page, true)
    more = true
    await seen(page, false)
    await page.getByText('crossings.rs').first().waitFor()
    more = false
    await page.goto(site.url + '#/agents')
    await page.locator('.view .row').first().waitFor()
    await page.getByText('Counted the gulls').waitFor({ state: 'detached' })
    await seen(page, true)
    more = true
    await seen(page, false)
    await page.getByText('Counted the gulls').first().waitFor()
  } finally {
    await page.unrouteAll({ behavior: 'wait' })
    await page.close()
  }
})

test('a page whose stream does not open shows what there is, and says that it is not live', async () => {
  const { page } = await opened('#/board', (page) => page.route('**/api/news?*', (route) => route.fulfill({ status: 503 })))
  try {
    await page.locator('.waiting .blocked').waitFor()
    await page.getByText(/Not live since/).waitFor()
  } finally {
    await page.close()
  }
})

test('a page that is hidden before its stream is open gets its answers all the same', async () => {
  const { page } = await opened('#/board', (page) => page.route('**/api/news?*', () => {}))
  try {
    await page.locator('main .place > *').first().waitFor()
    await seen(page, true)
    await page.locator('.waiting .blocked').waitFor()
  } finally {
    await page.close()
  }
})

test('the objects are not drawn before the tasks and memories are there that they hang on', async () => {
  const { page } = await opened('#/objects?from=task:p-5tb8e', (page) => page.route('**/api/tasks', () => {}))
  try {
    await page.locator('.kinds').getByText(/^Made [1-9]/).waitFor()
    assert.match(await page.locator('.picture').innerText(), /^Gathering its links/)
  } finally {
    await page.close()
  }
})
