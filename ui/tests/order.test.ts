// One question is asked again before it was answered, and the answers come in any order: the page never goes back to an
// older one, and shows each that is newer than what it has.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => {
  site = await praetorium()
  // What the server tells at its start is over before the tests tell their own news.
  const page = await site.open('#/board')
  await page.locator('.waiting .blocked').waitFor()
  await page.close()
})
after(() => site?.stop())

type Real = Record<string, any>
/** Opens a page that hears only the news of the test, and holds each answer to `question` until it is let go. They are
    counted from the last of those that are asked for by opening it. */
async function held(address: string, question: RegExp, opening: number, answer: (n: number, real: Real) => unknown, prepare = async (_: Page) => {}) {
  const page = await site.browser.newPage({ viewport: { width: 2560, height: 900 }, reducedMotion: 'reduce' })
  page.setDefaultTimeout(5000)
  await page.addInitScript(() => {
    window.EventSource = class extends EventSource {
      set onmessage(hear: (message: MessageEvent) => void) {
        addEventListener('told', (event) => hear(new MessageEvent('message', { data: (event as CustomEvent).detail })))
      }
    } as typeof EventSource
    // The answers that the page has read and has had its turn with.
    const own = window as unknown as { read: string[] }
    own.read = []
    const json = Response.prototype.json
    Response.prototype.json = function () {
      const is = json.call(this)
      void is.then(() => setTimeout(() => own.read.push(this.headers.get('nth') ?? '')))
      return is
    }
  })
  const answers: (() => Promise<void>)[] = []
  const heard = new Set<() => void>()
  await page.route((url) => question.test(url.pathname + url.search), (route) => {
    const n = answers.length + 1 - opening
    answers.push(async () => {
      const real = await (await route.fetch()).json()
      await route.fulfill({ json: answer(n, real), headers: { nth: String(n) } })
    })
    heard.forEach((look) => look())
  })
  /** Until the question was asked so many times. */
  const asked = (n: number) => new Promise<void>((done) => {
    const look = () => answers.length >= n && (heard.delete(look), done())
    heard.add(look)
    look()
  })
  await prepare(page)
  await page.goto(site.url + address)
  await asked(opening)
  return {
    page,
    /** Something happens after which it is asked once more. */
    again: async (how: () => Promise<unknown>) => {
      const n = answers.length
      await how()
      await asked(n + 1)
    },
    tell: (news: string) => page.evaluate((detail) => void dispatchEvent(new CustomEvent('told', { detail })), news),
    letGo: async (n: number) => {
      await answers[n + opening - 1]()
      await page.waitForFunction((n) => (window as unknown as { read: string[] }).read.includes(String(n)), n)
    },
  }
}

type Case = { name: string; address: string; question: RegExp; opening?: number; news: string; answer: (old: boolean, real: Real) => unknown; shows: (page: Page) => Promise<'old' | 'new' | 'neither'> }
/** What the page shows of two things that never stand there together. */
const which = (old: string, now: string) => async (page: Page) => {
  const [first, second] = [await page.locator(old).count(), await page.locator(now).count()]
  return first && !second ? 'old' : second && !first ? 'new' : 'neither'
}
const cases: Case[] = [
  {
    name: 'the open question on a board', address: '#/board', question: /^\/api\/agents\?live=true$/, news: 'agents',
    answer: (old, real) => (old ? { ...real, live: [] } : real),
    shows: which('.waiting :text("No open question recorded.")', '.waiting .blocked'),
  },
  {
    name: 'the name of a board', address: '#/board/0rder', question: /^\/api\/boards$/, news: 'boards',
    answer: (old, real) => ({ ...real, boards: [{ id: '0rder', name: old ? 'Old pier' : 'New pier', cards: [], shelf: [] }] }),
    shows: which('main :text-is("Old pier"), .line :text-is("Old pier")', 'main :text-is("New pier"), .line :text-is("New pier")'),
  },
  {
    name: 'who asked what', address: '#/start', question: /^\/api\/flow/, opening: 2, news: 'calls',
    answer: (old, real) => (old ? [] : real),
    shows: which(':text("No agent has asked")', '[aria-label^="Calls by"]'),
  },
  {
    name: 'the numbers of the objects', address: '#/objects', question: /^\/api\/counts$/, opening: 2, news: 'agents',
    answer: (old, real) => ({ ...real, calls: old ? 71 : 72 }),
    shows: which('.kinds :text-is("made 71")', '.kinds :text-is("made 72")'),
  },
  {
    name: 'who can open the pages', address: '#/start', question: /^\/api\/network$/, news: 'network',
    answer: (old, real) => ({ ...real, listen: old ? 'all' : 'loopback' }),
    shows: which('button[aria-label="Network: All"]', 'button[aria-label="Network: Loopback"]'),
  },
]

for (const { name, address, question, opening = 1, news, answer, shows } of cases) {
  test(`${name}: an older answer that comes after a newer one does not take its place`, async () => {
    const { page, again, tell, letGo } = await held(address, question, opening, (n, real) => answer(!n, real))
    try {
      await again(() => tell(news))
      await letGo(1)
      assert.equal(await shows(page), 'new')
      await letGo(0)
      assert.equal(await shows(page), 'new', 'after the older answer')
    } finally {
      await page.close()
    }
  })

  test(`${name}: an answer is shown also when it was asked again already`, async () => {
    const { page, again, tell, letGo } = await held(address, question, opening, (n, real) => answer(!(n % 2), real))
    try {
      for (const n of [0, 1, 2]) {
        await again(() => tell(news))
        await letGo(n)
        assert.equal(await shows(page), n % 2 ? 'new' : 'old', `answer ${n}, while ${n + 1} is waited for`)
      }
    } finally {
      await page.close()
    }
  })
}

test('more ended agents that were asked for with another filter are not added to the list', async () => {
  const ended = (real: Real, name: string) => ({ ...real, ended: [{ ...(real.ended[0] ?? real.live[0]), state: 'ended', id: name, name }], total: 5 })
  const { page, again, letGo } = await held('#/agents', /^\/api\/agents\?.*offset=/, 0, (_, real) => ended(real, 'Rang the bell'), (page) =>
    page.route((url) => url.pathname === '/api/agents' && !/live=|offset=/.test(url.search), async (route) => {
      const real = await (await route.fetch()).json()
      await route.fulfill({ json: ended(real, route.request().url().includes('project=') ? 'Lit the lamp' : 'Swept the pier') })
    }))
  try {
    await again(() => page.getByRole('button', { name: 'Show 100 more' }).click())
    await page.evaluate(() => void (location.hash = '#/agents?project=harbour'))
    await page.getByText('Lit the lamp').first().waitFor()
    await letGo(1)
    assert.equal(await page.getByText('Rang the bell').count(), 0)
  } finally {
    await page.close()
  }
})
