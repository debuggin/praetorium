import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

async function shown(page: Page) {
  await page.goto(site.url + '#/board')
  await page.locator('.waiting .blocked').waitFor()
  await page.locator('.loaded .share').first().waitFor()
  await page.evaluate(() => document.fonts.ready)
}

test('the board answers from the harbour records, including the difference between a question and a last line', async () => {
  const page = await site.browser.newPage({ viewport: { width: 2560, height: 720 }, reducedMotion: 'reduce', timezoneId: 'UTC' })
  const asked: string[] = []
  page.on('request', (request) => asked.push(new URL(request.url()).pathname))
  try {
    await shown(page)
    assert.deepEqual(await page.locator('.waiting .words').allTextContents(), ['Should the group discount apply to the return crossing too?'])
    assert.match(await page.locator('.waiting .reply').innerText(), /Night watch\s+Ended its turn.*\s+The pier is painted\./)
    assert.match(await page.locator('.waiting .by').innerText(), /Fares for groups · 8 min ago/)
    assert.equal(await page.locator('.waiting .blocked').getAttribute('data-in'), 'task:p-5tb8e')
    // A last line begins under the name of its card, as the question above it does.
    const left = (of: string) => page.locator('.waiting ' + of).first().evaluate((one) => {
      const words = document.createRange()
      words.selectNodeContents(one)
      return words.getBoundingClientRect().left
    })
    assert.deepEqual([await left('.reply .cut'), await left('.words')].map((x) => Math.round(x)), Array(2).fill(Math.round(await left('h2'))))
    const crew = await page.locator('.crew').innerText()
    assert.match(crew, /25 min\s+cargo build --release/)
    assert.match(crew, /Ended its turn · The pier is painted\./)
    assert.match(crew, /Ended its turn · Sunday is missing\./)
    assert.equal(crew.match(/Waits for you/g)?.length, 1)
    assert.deepEqual(await page.locator('.queue a').evaluateAll((rows) => rows.map((row) => row.getAttribute('data-in'))), [
      'task:p-b0ard', 'task:p-s1gns', 'task:p-be115', 'task:p-gu11s', 'task:p-8wq2r', 'task:p-fa4es',
    ])
    assert.match(await page.locator('.queue .claimed').first().innerText(), /Agent ended/)
    assert.match(await page.locator('.queue .claimed').last().innerText(), /Fares for groups · waits for you/)
    const finished = await page.evaluate(async () => {
      const { items } = await (await fetch('/api/tasks')).json()
      const midnight = new Date().setHours(0, 0, 0, 0)
      return items.filter((item: { state: string; states: [number, string][] }) =>
        ['completed', 'closed'].includes(item.state) && item.states.at(-1)![0] >= midnight).length
    })
    assert.deepEqual(await page.locator('.day .number').allTextContents(), [String(finished), '0'])
    const load = await page.evaluate(async () => (await fetch('/api/load')).json())
    const { cpu, memory, disks, gpu } = load.whole
    const percent = (n: number) => Math.round(n) + '%'
    assert.deepEqual(await page.locator('.reading p > span:not(.widest)').allTextContents(),
      [percent(cpu), percent(100 * memory[0] / memory[1]), 'Pier ' + percent(disks[0].busy), percent(gpu.busy)])
    assert.equal(await page.locator('.hour svg[role=img] circle:not([opacity])').count(), 4)
    assert.equal(await page.locator('.loaded .share').first().getAttribute('data-in'), 'agent:' + load.agents[0].agent)
    assert.match(await page.locator('.loaded .share').first().innerText(), /most by rustc \(4\)\s+32%/)
    assert.ok(!asked.includes('/api/allowances') && !asked.includes('/api/used'))
    await page.locator('.waiting .question').focus()
    await page.keyboard.press('Enter')
    await page.locator('.panel .inner').waitFor()
    await page.keyboard.press('Escape')
    await page.waitForURL(site.url + '#/board')
  } finally {
    await page.close()
  }
})

test('an agent leaving while the pointer holds its row clears the question, and missing counters stay unknown', async () => {
  const page = await site.browser.newPage({ viewport: { width: 2560, height: 720 }, reducedMotion: 'reduce' })
  try {
    await page.addInitScript(() => {
      window.EventSource = class extends EventSource {
        constructor(url: string | URL) {
          super(url)
          window.addEventListener('change-agents', () => this.dispatchEvent(new MessageEvent('message', { data: 'agents' })))
        }
      }
    })
    await shown(page)
    await page.locator('.crew .entry').filter({ hasText: 'Fares for groups' }).hover()
    await page.route('**/api/agents?live=true', async (route) => {
      const answer = await (await route.fetch()).json()
      answer.live = answer.live.filter((one: { name: string }) => one.name !== 'Fares for groups')
      await route.fulfill({ json: answer })
    })
    await page.evaluate(() => window.dispatchEvent(new Event('change-agents')))
    await page.locator('.waiting .question').waitFor({ state: 'detached' })
    await page.locator('.waiting .reply').waitFor()
    assert.doesNotMatch(await page.locator('main').innerText(), /waits for you/i)
    await page.route('**/api/agents?live=true', async (route) => {
      const answer = await (await route.fetch()).json()
      await route.fulfill({ json: { ...answer, live: [] } })
    })
    await page.evaluate(() => window.dispatchEvent(new Event('change-agents')))
    await page.getByText('No open question recorded.').waitFor()
    // When it isn't known which programs run, nothing says that nobody works.
    const unseen = 'Which programs run on Windows is not known: no way there.'
    await page.route('**/api/state', async (route) => route.fulfill({ json: { ...(await (await route.fetch()).json()), unseen } }))
    await page.evaluate(() => window.dispatchEvent(new Event('change-agents')))
    await page.getByText(unseen).nth(1).waitFor()
    assert.doesNotMatch(await page.locator('main').innerText(), /No live agents|No open question/)
    await page.unroute('**/api/state')

    await page.route('**/api/load', (route) => route.fulfill({ json: {
      at: Date.now(), whole: { threads: 1, cpu: null, memory: null, disks: [], gpu: null }, agents: [], hour: [], untold: [],
    } }))
    await page.reload()
    await page.locator('.reading').first().waitFor()
    assert.deepEqual(await page.locator('.reading p > span:not(.widest)').allTextContents(), Array(4).fill('Unknown'))
    assert.equal(await page.locator('.loaded .hold, .hour').count(), 0)
  } finally {
    await page.unrouteAll({ behavior: 'wait' })
    await page.close()
  }
})

test('an hour that was not measured from its beginning, and has a gap, is drawn without an error in the console', async () => {
  const page = await site.browser.newPage({ viewport: { width: 2560, height: 720 }, reducedMotion: 'reduce' })
  const said: string[] = []
  page.on('console', (message) => message.type() === 'error' && said.push(message.text()))
  page.on('pageerror', (error) => said.push(error.message))
  try {
    // As after a restart: nothing before the last forty minutes, and a stretch within them of which nothing is known.
    await page.route('**/api/load', async (route) => {
      const load = await (await route.fetch()).json()
      load.hour = load.hour.slice(-80)
      for (const point of load.hour.slice(20, 30)) Object.assign(point, { cpu: null, memory: null, gpu: null, disks: {} })
      await route.fulfill({ json: load })
    })
    await page.goto(site.url + '#/board')
    await page.locator('.load .hour rect[fill]').nth(7).waitFor()
    assert.equal(await page.locator('.load .hour svg').count(), 4)
    assert.deepEqual(said, [])
  } finally {
    await page.close()
  }
})

test('a large queue gives the urgent few and opens the rest in Tasks', async () => {
  const page = await site.browser.newPage({ viewport: { width: 2048, height: 576 }, hasTouch: true })
  try {
    await page.route('**/api/tasks', async (route) => {
      const answer = await (await route.fetch()).json()
      const original = answer.items.find((item: { id: string }) => item.id === 'p-b0ard')
      for (let n = 0; n < 1100; n++) answer.items.push({ ...original, id: 'p-' + (10000 + n), priority: 4, title: original.title.repeat(8) })
      await route.fulfill({ json: answer })
    })
    await shown(page)
    assert.equal(await page.locator('.queue .number').first().innerText(), '1104')
    assert.ok(await page.locator('.queue .hold').count() < 12)
    assert.equal(await page.locator('.queue .task').first().getAttribute('data-in'), 'task:p-b0ard')
    await page.getByRole('link', { name: 'All 1104 Ready in Tasks' }).tap()
    await page.waitForURL(/#\/tasks\?project=all&hide=claimed,waiting,finished,closed/)
    await page.locator('.column .task').last().waitFor()
    assert.equal(await page.locator('.column .task').count(), 1104)
  } finally {
    await page.close()
  }
})

for (const theme of ['dark', 'light'] as const)
  test(`the harbour fits both screens at 100% and 125%, ${theme}, and opens in place by touch`, async () => {
    const page = await site.browser.newPage({ hasTouch: true, colorScheme: theme, reducedMotion: 'reduce' })
    const errors: string[] = []
    page.on('pageerror', (error) => errors.push(error.message))
    try {
      await shown(page)
      for (const [width, height] of [[2560, 720], [2048, 576], [1080, 1920], [864, 1536]]) {
        await page.setViewportSize({ width, height })
        const result = await page.evaluate(async () => {
          await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
          const root = document.documentElement
          const cards = [...document.querySelectorAll('.stand')]
          const overflow = cards.filter((card) => {
            const content = card.querySelector('.content')!
            const box = card.getBoundingClientRect()
            return box.left < 0 || box.top < 0 || box.right > innerWidth || box.bottom > innerHeight ||
              content.scrollWidth > content.clientWidth || (content.scrollHeight > content.clientHeight && !content.querySelector('.reply, .share'))
          }).map((card) => card.querySelector('h2')?.textContent)
          const misses = [...document.querySelectorAll('.cards .hold')].filter((hold) =>
            ['a.row', '.copy'].some((selector) => {
              const box = hold.querySelector(selector)?.getBoundingClientRect()
              return !box || box.width < 44 || box.height < 44
            })).length
          return { width: root.scrollWidth, height: root.scrollHeight, theme: root.dataset.theme, cards: cards.length, overflow, misses }
        })
        assert.deepEqual(result, { width, height, theme, cards: 6, overflow: [], misses: 0 })
      }
      await page.locator('.waiting .blocked').tap()
      await page.waitForURL(/way=task:p-5tb8e/)
      await page.getByRole('button', { name: 'One step out', exact: true }).tap()
      await page.waitForURL(site.url + '#/board')
      assert.deepEqual(errors, [])
    } finally {
      await page.close()
    }
  })

test('Start says why it is not known who works, and counts nobody', async () => {
  const page = await site.browser.newPage({ viewport: { width: 1600, height: 900 }, reducedMotion: 'reduce' })
  const unseen = 'Which programs run on Windows is not known: no way there.'
  try {
    await page.route('**/api/state', async (route) => route.fulfill({ json: { ...(await (await route.fetch()).json()), unseen } }))
    await page.route('**/api/agents?live=true', async (route) => {
      const answer = await (await route.fetch()).json()
      await route.fulfill({ json: { ...answer, live: answer.live.map((one: object) => ({ ...one, state: 'unknown', why: unseen, doing: [] })) } })
    })
    await page.goto(site.url + '#/start')
    const work = page.locator('.card', { hasText: 'Active now' })
    await work.getByText(unseen).waitFor()
    assert.doesNotMatch(await work.innerText(), /\d\s*active|No agent/)
  } finally {
    await page.unrouteAll({ behavior: 'wait' })
    await page.close()
  }
})
