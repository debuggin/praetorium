// Who asked what, on a phone: every name is there whole and can be read, and a finger follows the ways.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

type Way = { app: string; account: string | null; model: string | null; tool: string; count: number; fresh: number }
const KEEPER = 'the.keeper.of.the.long.pier.and.its.lights@tickets.harbour.example'
const DAY: Way[] = [
  { app: 'claude', account: 'mate@harbour.example', model: 'opus', tool: 'pensum', count: 1900, fresh: 60 },
  { app: 'claude', account: 'mate@harbour.example', model: 'opus', tool: 'tabula', count: 500, fresh: 0 },
  { app: 'claude', account: KEEPER, model: 'opus', tool: 'tabula', count: 700, fresh: 30 },
  { app: 'claude', account: KEEPER, model: 'haiku', tool: 'forma', count: 9, fresh: 0 },
  { app: 'codex', account: 'pilot@harbour.example', model: 'astra', tool: 'forma', count: 150, fresh: 90 },
  { app: 'codex', account: 'pilot@harbour.example', model: null, tool: 'pensum', count: 40, fresh: 0 },
  { app: 'antigravity', account: 'gull@harbour.example', model: 'Helium of the Harbour (XHigh)', tool: 'forma', count: 35, fresh: 35 },
]
const APPS = ['claude', 'codex', 'antigravity']
/** Fifteen models and nine accounts. */
const MANY: Way[] = Array.from({ length: 45 }, (_, n) => ({
  app: APPS[n % 3], account: n % 9 ? `sailor-${n % 9}@harbour.example` : KEEPER, model: `Harbour model ${n % 15} (High)`, tool: ['pensum', 'tabula', 'forma'][(n >> 1) % 3], count: 1 + ((n * 37) % 400), fresh: n % 4 ? 0 : 1,
}))

async function on(width: number, ways: Way[], look: (page: Page) => Promise<void>, colorScheme: 'light' | 'dark' = 'dark') {
  const context = await site.browser.newContext({ viewport: { width, height: 844 }, isMobile: true, hasTouch: true, colorScheme })
  try {
    const page = await context.newPage()
    const wrong: string[] = []
    page.on('pageerror', (e) => wrong.push(e.message))
    await page.route('**/api/flow?*', (route) => route.fulfill({ json: ways }))
    await page.goto(`${site.url}#/start`)
    await page.locator('.asked [data-band]').first().waitFor({ state: 'attached' })
    await page.locator('.asked').evaluate((card) => card.scrollIntoView({ block: 'start', behavior: 'instant' }))
    await page.waitForTimeout(500)
    await look(page)
    assert.deepEqual(wrong, [])
  } finally {
    await context.close()
  }
}
const names = (page: Page) => page.locator('.asked .name')
const says = (page: Page) => page.locator('.asked .says').innerText()
const lit = (page: Page) => page.locator('.asked .lit[data-band]').count()
/** A point where only this band is, or none. */
const free = (page: Page, id: string) =>
  page.locator('.asked [data-band]').evaluateAll((bands, id) => {
    const band = bands.find((band) => (band as SVGElement).dataset.band === id)!
    const area = band.closest('svg')!.getBoundingClientRect()
    const boxes = [...document.querySelectorAll('.asked .name text, .asked svg:has(.name) rect')].map((one) => one.getBoundingClientRect())
    for (let x = area.x; x < area.right; x += 3)
      for (let y = Math.max(area.y, 80); y < Math.min(area.bottom, innerHeight - 90); y += 3) {
        const away = Math.min(...boxes.map((box) => Math.hypot(Math.max(box.x - x, x - box.right, 0), Math.max(box.y - y, y - box.bottom, 0))))
        if (away > 10 && document.elementFromPoint(x, y)?.closest('[data-band]') === band) return { x, y }
      }
    return null
  }, id)

for (const width of [390, 360])
  for (const [day, ways] of [['a day', DAY], ['fifteen models and nine accounts', MANY]] as const)
    test(`every name is whole, readable and free at ${width}: ${day}`, () =>
      on(width, ways, async (page) => {
        const found = await page.locator('.asked').evaluate((card) => {
          const all = [...card.querySelectorAll('.name')]
          const svg = card.querySelector('svg:has(.name)')!.getBoundingClientRect()
          // The letters alone, without the edge around them.
          const boxOf = (one: Element) => {
            const { x, y, width, height } = one.querySelector('text')!.getBBox()
            return { x, y, right: x + width, bottom: y + height }
          }
          const content = card.querySelector('.content')!
          const boxes = all.map((one) => ({ said: one.textContent!, box: boxOf(one) }))
          return {
            said: boxes.map(({ said }) => said),
            small: all.filter((one) => [...one.querySelectorAll('tspan')].some((part) => Number.parseFloat(getComputedStyle(part).fontSize) < 14)).length,
            outside: boxes.filter(({ box }) => box.x < -1 || box.right > svg.width + 1 || box.y < -1 || box.bottom > svg.height + 1).map(({ said }) => said),
            over: boxes.flatMap(({ said, box }, n) => boxes.slice(n + 1).filter(({ box: b }) => box.x < b.right && b.x < box.right && box.y < b.bottom - 2 && b.y < box.bottom - 2).map((other) => `${said} and ${other.said}`)),
            hidden: [content.scrollHeight - content.clientHeight, content.scrollWidth - content.clientWidth],
          }
        })
        const apps = ways.map((way) => `${way.app}|${way.account}`)
        assert.equal(found.said.length, new Set(apps).size + new Set(ways.map((way) => way.model)).size + new Set(ways.map((way) => way.tool)).size)
        for (const { account, model, tool } of ways) for (const name of [account!, model ?? 'Model unknown', tool]) assert.ok(found.said.some((said) => said.includes(name)), name)
        assert.deepEqual([found.small, found.outside, found.over, found.hidden], [0, [], [], [0, 0]])
      }))

test('a tap lights the way of a name, the second one opens its calls, and back leads home', () =>
  on(390, DAY, async (page) => {
    assert.equal(await lit(page), 0)
    const astra = names(page).filter({ hasText: 'astra' })
    await astra.locator('text').tap()
    assert.equal(await lit(page), 1)
    assert.match(await says(page), /^astra: 150 calls, 90 in the last hour\. forma 150\. Tap it again/)
    assert.deepEqual((await page.locator('.asked .name:not(.dim)').allTextContents()).map((said) => said.replace(/[\d,]+$/, '')).length, 3, 'its account, itself and its tool')
    assert.equal(await astra.getAttribute('aria-pressed'), 'true')

    // Another name takes the light; a tap beside all of them puts it out.
    await names(page).filter({ hasText: 'pensum' }).locator('text').tap()
    assert.match(await says(page), /^pensum: 1,940 calls, 60 in the last hour\. opus 1,900, Model unknown 40\./)
    await page.locator('.asked h2').tap()
    assert.equal(await lit(page), 2, 'outside of the picture nothing changes')
    const beside = await page.locator('.asked svg:has(.name)').evaluate((svg) => {
      const area = svg.getBoundingClientRect()
      const all = [...svg.querySelectorAll('text, rect')].map((one) => one.getBoundingClientRect())
      for (let y = area.y; y < Math.min(area.bottom, innerHeight - 90); y += 4)
        for (let x = area.x; x < area.right; x += 4) {
          if (all.some((box) => Math.hypot(Math.max(box.x - x, x - box.right, 0), Math.max(box.y - y, y - box.bottom, 0)) < 24)) continue
          let clear = true
          for (let dx = -24; dx <= 24 && clear; dx += 4) for (let dy = -24; dy <= 24 && clear; dy += 4) clear = !document.elementFromPoint(x + dx, y + dy)?.closest('[data-band]')
          if (clear) return { x, y }
        }
      return null
    })
    assert.ok(beside, 'there is a free place in the picture')
    await page.touchscreen.tap(beside.x, beside.y)
    assert.equal(await lit(page), 0)

    await astra.locator('text').tap()
    await astra.locator('text').tap()
    await page.waitForURL(/#\/history\?.*model=astra/)
    await page.goBack()
    await page.locator('.asked [data-band]').first().waitFor({ state: 'attached' })
    assert.match(page.url(), /#\/start$/)
    assert.equal(await lit(page), 0)
  }))

test('a tap on a band lights that way alone, and the second one opens its calls', () =>
  on(390, DAY, async (page) => {
    const at = await free(page, 'claude|mate@harbour.example|opus|tabula')
    assert.ok(at, 'the band can be touched')
    await page.touchscreen.tap(at.x, at.y)
    assert.equal(await lit(page), 1)
    assert.match(await says(page), /^Claude Code \(mate@harbour\.example\), opus, tabula: 500 calls\. Tap it again/)
    await page.touchscreen.tap(at.x, at.y)
    await page.waitForURL(/#\/history\?/)
    const asked = new URLSearchParams(page.url().split('?')[1])
    assert.deepEqual([asked.get('app'), asked.get('account'), asked.get('model'), asked.get('tool')], ['claude', 'mate@harbour.example', 'opus', 'tabula'])
  }))

test('the keyboard does what a finger does', () =>
  on(390, DAY, async (page) => {
    await names(page).filter({ hasText: 'forma' }).focus()
    await page.keyboard.press('Enter')
    assert.equal(await lit(page), 3)
    await page.keyboard.press('Enter')
    await page.waitForURL(/#\/history\?.*tool=forma/)
  }))

test('a larger window keeps the boxes', async () => {
  const page = await site.open('#/start')
  try {
    await page.locator('.asked foreignObject').first().waitFor()
    for (const [width, height] of [[820, 1180], [1366, 700], [1920, 950]]) {
      const before = await page.locator('.asked .fill svg').getAttribute('width')
      await page.setViewportSize({ width, height })
      // The picture is drawn anew for the room that its card has now, with boxes or with names.
      await page.waitForFunction((before) => {
        const svg = document.querySelector('.asked .fill svg')
        const drawn = svg?.getAttribute('width')
        return drawn && drawn !== before && Number(drawn) === svg!.parentElement!.clientWidth
      }, before)
      assert.ok(await page.locator('.asked foreignObject').count(), `${width}`)
      assert.equal(await names(page).count(), 0, `${width}`)
    }
  } finally {
    await page.close()
  }
})
