// The point that runs along a strand when a call comes in: as fast on each strand, all the way, and none for whoever asked
// their system for less movement.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

type Run = { far: number; long: number; even: boolean; ended: boolean }
/** Opens Start and gives what lets calls come in. */
async function strands(width: number, reducedMotion?: 'reduce') {
  const context = await site.browser.newContext({ viewport: { width, height: 900 }, reducedMotion })
  const page = await context.newPage()
  await page.addInitScript(() => {
    window.EventSource = class extends EventSource {
      constructor(url: string | URL) {
        super(url)
        addEventListener('calls', () => this.dispatchEvent(new MessageEvent('message', { data: 'calls' })))
      }
    }
    // Each point as the browser moves it: how far, how long, how evenly, and whether it came to its end.
    const own = window as unknown as { seen: Run[] }
    own.seen = []
    addEventListener('animationstart', (event) => {
      const point = event.target as Element
      if (!point.matches('.loom i')) return
      const [{ effect }] = point.getAnimations()
      const [first, last] = [0, 1].map((n) => new DOMMatrix(String((effect as KeyframeEffect).getKeyframes()[n].transform).replace('none', '')).m41)
      const one: Run = { far: last - first, long: Number(effect!.getTiming().duration), even: (effect as KeyframeEffect).getKeyframes().every(({ easing }) => easing === 'linear'), ended: false }
      own.seen.push(one)
      point.addEventListener('animationend', () => (one.ended = true))
    })
  })
  const later: [number, string, number][] = []
  await page.route('**/api/strip?*', async (route) => {
    const answer = await (await route.fetch()).json()
    await route.fulfill({ json: [...answer, ...later] })
  })
  await page.goto(`${site.url}#/start`)
  // Without the first marks, a new call would be part of the opening picture.
  await page.getByRole('button', { name: /^[1-9][\d,]* calls? in the last/ }).waitFor()
  const come = async (...tools: string[]) => {
    for (const tool of tools) later.push([Date.now() + later.length, tool, 1])
    const told = page.waitForResponse('**/api/strip?*')
    await page.evaluate(() => dispatchEvent(new Event('calls')))
    await told
  }
  const seen = () => page.evaluate(() => (window as unknown as { seen: Run[] }).seen)
  const strand = await page.locator('.loom').evaluate((one) => one.clientWidth - 56)
  return { page, context, come, seen, strand }
}

test('a longer strand takes longer, at the same even pace, and the eye can follow', async () => {
  const long: number[] = []
  for (const width of [1000, 1900]) {
    const { page, context, come, seen, strand } = await strands(width)
    try {
      await come('pensum')
      await page.locator('.loom i').waitFor()
      await page.locator('.loom i').waitFor({ state: 'detached' })
      const [one] = await seen()
      assert.deepEqual(one, { far: strand, long: (strand / 360) * 1000, even: true, ended: true })
      long.push(one.long)
    } finally {
      await context.close()
    }
  }
  assert.ok(long[1] > long[0], String(long))
})

test('calls that come in behind each other all run their whole way, beside each other', async () => {
  const { page, context, come, seen, strand } = await strands(1200)
  try {
    // Each is held on its way until all have come, or on a slow machine the first would have ended before the last begins.
    await page.evaluate(() => addEventListener('animationstart', ({ target }) => (target as Element).matches('.loom i') && (target as Element).getAnimations()[0].pause()))
    const held = (count: number) => page.waitForFunction((count) => [...document.querySelectorAll('.loom i')].filter((one) => one.getAnimations()[0]?.playState === 'paused').length === count, count)
    await come('pensum')
    await held(1)
    await come('pensum', 'tabula')
    await held(3)
    await come('forma')
    await held(4)
    await page.evaluate(() => { for (const one of document.querySelectorAll('.loom i')) one.getAnimations()[0].play() })
    await page.waitForFunction(() => !document.querySelector('.loom i'))
    const all = await seen()
    assert.equal(all.length, 4)
    for (const { far, ended } of all) assert.deepEqual([far, ended], [strand, true])
  } finally {
    await context.close()
  }
})

test('nothing runs for somebody who asked for less movement', async () => {
  const { page, context, come, seen } = await strands(1200, 'reduce')
  try {
    await come('pensum', 'forma')
    await page.waitForTimeout(500)
    assert.deepEqual(await seen(), [])
  } finally {
    await context.close()
  }
})
