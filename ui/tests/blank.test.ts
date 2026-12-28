// The picture of a graph is never empty while another one is laid out, as when its root goes to the other side or one
// chooses another of the three graphs: until the new one can be drawn, the one before it stands.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser } from 'playwright-core'
import { pagesNow } from './pages.ts'
import { still, STILL } from './still.ts'

let browser: Browser
let dist: string
before(async () => {
  dist = await pagesNow('blank')
  browser = await chromium.launch({ channel: 'chrome', headless: true })
})
after(() => browser?.close())

for (const [name, phone] of [['wide', false], ['phone', true]] as const)
  test(`${name}: the graph is never blank from one picture to the next`, async () => {
    const { page, wrong, go, close } = await still(browser, dist, phone ? { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true } : { viewport: { width: 1600, height: 900 } }, 'dark')
    try {
      await page.addInitScript(() => {
        // Laying out takes its time here, so that what stands meanwhile is seen in many frames.
        const { postMessage } = Worker.prototype
        Worker.prototype.postMessage = function (this: Worker, ...all: unknown[]) {
          setTimeout(() => (postMessage as (...all: unknown[]) => void).apply(this, all), 200)
        } as typeof postMessage
        const own = window as unknown as { frames: { canvas: number; filled: number }[] }
        own.frames = []
        const known: Element[] = []
        const look = () => {
          // After everything that belongs to this frame, so that it is what will be shown.
          setTimeout(() => {
            const canvas = document.querySelector<HTMLCanvasElement>('canvas[role=application]')
            if (!canvas) return void own.frames.push({ canvas: -1, filled: 0 })
            if (!known.includes(canvas)) known.push(canvas)
            const { data } = canvas.getContext('2d')!.getImageData(0, 0, canvas.width, canvas.height)
            let filled = 0
            for (let n = 3; n < data.length; n += 4 * 7) if (data[n]) filled++
            own.frames.push({ canvas: known.indexOf(canvas), filled })
          })
          requestAnimationFrame(look)
        }
        Object.assign(window, { watch: () => ((own.frames.length = 0), requestAnimationFrame(look)) })
      })
      await go(STILL.graph)
      await page.waitForTimeout(1200)
      await page.evaluate(() => (window as unknown as { watch: () => void }).watch())
      const press = async (button: string | RegExp) => {
        if (phone && !(await page.locator('#side').isVisible())) await page.getByRole('button', { name: 'Parts of Graph' }).tap()
        const target = page.getByRole('button', { name: button })
        await (phone ? target.tap() : target.click())
        await page.waitForTimeout(700)
        const frames = await page.evaluate(() => (window as unknown as { frames: { canvas: number; filled: number }[] }).frames.splice(0))
        assert.ok(frames.length > 5, `${frames.length} frames`)
        assert.equal(frames.filter(({ filled }) => !filled).length, 0, `${button}: so many of ${frames.length} frames are blank`)
      }
      await press(phone ? 'Root at bottom' : 'Root on right')
      await press(phone ? 'Root at top' : 'Root on left')
      for (const graph of ['What belongs to what', 'Linked memories', 'What waits for what']) await press(graph)
      assert.deepEqual(wrong, [])
    } finally {
      await close()
    }
  })

test('a graph that comes after one without any height is drawn as soon as there is room', async () => {
  const { page, wrong, go, close } = await still(browser, dist, { viewport: { width: 1600, height: 900 } }, 'dark')
  try {
    await go(STILL.graph)
    await page.waitForTimeout(1200)
    const canvas = page.locator('canvas[role=application]')
    const size = () => canvas.evaluate((one: HTMLCanvasElement) => [one.width, one.height])
    await page.evaluate(() => document.head.insertAdjacentHTML('beforeend', '<style id="fold">.graph { height: 0 !important; min-height: 0 !important; flex: none !important }</style>'))
    await page.waitForTimeout(300)
    assert.equal((await size())[1], 0, 'it is folded')
    await page.getByRole('button', { name: 'Root on right' }).click()
    await page.waitForTimeout(500)
    await page.evaluate(() => document.getElementById('fold')!.remove())
    await page.waitForTimeout(700)
    assert.ok((await size())[1] > 0)
    const filled = await canvas.evaluate((one: HTMLCanvasElement) => one.getContext('2d')!.getImageData(0, 0, one.width, one.height).data.some(Boolean))
    assert.deepEqual([filled, wrong], [true, []])
  } finally {
    await close()
  }
})
