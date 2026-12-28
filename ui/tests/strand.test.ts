// The point that runs along a strand when a call comes in: as fast on each strand, all the way, and none for whoever asked
// their system for less movement.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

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
    // Each point as it is seen: when it was there first and last, and how far it had come.
    const own = window as unknown as { seen: Map<Element, { from: number; to: number; far: number; steps: number[] }> }
    own.seen = new Map()
    const look = (now: number) => {
      for (const point of document.querySelectorAll('.loom i')) {
        const x = point.getBoundingClientRect().x
        const one = own.seen.get(point) ?? { from: now, to: now, far: 0, steps: [] }
        one.to = now
        one.steps.push(x)
        one.far = x - one.steps[0]
        own.seen.set(point, one)
      }
      requestAnimationFrame(look)
    }
    requestAnimationFrame(look)
  })
  const later: [number, string, number][] = []
  await page.route('**/api/strip?*', async (route) => {
    const answer = await (await route.fetch()).json()
    await route.fulfill({ json: [...answer, ...later] })
  })
  await page.goto(`${site.url}#/start`)
  await page.locator('.loom').waitFor()
  await page.waitForTimeout(800)
  const come = async (...tools: string[]) => {
    for (const tool of tools) later.push([Date.now() + later.length, tool, 1])
    const told = page.waitForResponse('**/api/strip?*')
    await page.evaluate(() => dispatchEvent(new Event('calls')))
    await told
  }
  const seen = () => page.evaluate(() => [...(window as unknown as { seen: Map<Element, { from: number; to: number; far: number; steps: number[] }> }).seen.values()])
  const strand = await page.locator('.loom').evaluate((one) => one.clientWidth - 56)
  return { page, context, come, seen, strand }
}

test('a longer strand takes longer, at the same even pace, and the eye can follow', async () => {
  const paces: number[] = []
  for (const width of [1000, 1900]) {
    const { page, context, come, seen, strand } = await strands(width)
    try {
      await come('pensum')
      await page.locator('.loom i').waitFor()
      await page.locator('.loom i').waitFor({ state: 'detached' })
      const [one] = await seen()
      assert.ok(Math.abs(one.far - strand) < 15, `all the way: ${one.far} of ${strand}`)
      paces.push(one.far / (one.to - one.from))
      const half = one.steps[Math.floor(one.steps.length / 2)] - one.steps[0]
      assert.ok(Math.abs(half / one.far - 0.5) < 0.08, `even: ${half} of ${one.far} in half the time`)
    } finally {
      await context.close()
    }
  }
  assert.ok(paces.every((pace) => Math.abs(pace - 0.3) < 0.02), `pixels a millisecond: ${paces}`)
})

test('calls that come in behind each other all run their whole way, beside each other', async () => {
  const { page, context, come, seen, strand } = await strands(1200)
  try {
    await come('pensum')
    await page.waitForTimeout(400)
    await come('pensum', 'tabula')
    await page.waitForTimeout(400)
    await come('forma')
    assert.equal(await page.locator('.loom i').count(), 4)
    await page.waitForFunction(() => !document.querySelector('.loom i'))
    const all = await seen()
    assert.equal(all.length, 4)
    for (const { far } of all) assert.ok(Math.abs(far - strand) < 15, `${far} of ${strand}`)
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
