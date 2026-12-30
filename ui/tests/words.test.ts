// A box keeps its words as they shrink. The title beside it waits until they have begun to fade.
// All that is painted is noted, frame by frame, from very near to very far.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser } from 'playwright-core'
import { pagesNow } from './pages.ts'
import { still, STILL } from './still.ts'

let browser: Browser
let dist: string
before(async () => {
  dist = await pagesNow('words')
  browser = await chromium.launch({ channel: 'chrome', headless: true })
})
after(() => browser?.close())

type Frame = { k: number; boxes: number; bare: number; inside: number; beside: number }

/** In the page: what one drawing of the graph paints, by the calls that paint it. */
function note() {
  const own = window as unknown as { frames: Frame[] }
  own.frames = []
  type Now = { k: number; boxes: [x: number, y: number, h: number][]; words: Map<string, number>; beside: number }
  let now: Now | null = null
  const pen = CanvasRenderingContext2D.prototype
  const { clearRect, roundRect, fillText, drawImage } = pen
  const graph = (c: CanvasRenderingContext2D) => c.canvas.isConnected && c.canvas.getAttribute('role') === 'application'
  const close = () => {
    if (!now?.boxes.length) return
    const strengths = now.boxes.map(([x, y]) => now!.words.get(`${x} ${y}`) ?? 0)
    own.frames.push({ k: now.k, boxes: now.boxes.length, bare: strengths.filter((one) => !one).length, inside: Math.max(...strengths), beside: now.beside })
  }
  const at = (x: number, y: number) => `${x} ${y}`
  pen.clearRect = function (...area) {
    if (graph(this)) close(), (now = { k: 0, boxes: [], words: new Map(), beside: 0 })
    return clearRect.apply(this, area)
  }
  pen.roundRect = function (x, y, w, h, r) {
    if (graph(this) && (r === 10 || r === 9) && h! > 20) (now!.k = this.getTransform().a), now!.boxes.push([x, y, h!])
    return roundRect.call(this, x, y, w, h, r)
  }
  pen.fillText = function (text, x, y) {
    if (graph(this)) {
      const inside = now!.boxes.find(([bx, by, h]) => (x === bx + 11 || x === bx + 28) && y > by && y < by + h && this.getTransform().a === now!.k)
      if (inside) now!.words.set(at(inside[0], inside[1]), this.globalAlpha)
      else if (this.getTransform().e === 0) now!.beside = Math.max(now!.beside, this.globalAlpha)
    }
    return fillText.call(this, text, x, y)
  }
  pen.drawImage = function (...all: unknown[]) {
    if (graph(this) && all.length === 9) now!.words.set(at(all[5] as number, all[6] as number), this.globalAlpha)
    return (drawImage as (...all: unknown[]) => void).apply(this, all)
  } as typeof drawImage
}

for (const [name, address, phone] of [
  ['what blocks what', STILL.graph],
  ['what belongs to what', STILL['graph of epics']],
  ['objects', STILL.objects],
  ['on a phone', STILL.graph, true],
  ['epics on a phone', STILL['graph of epics'], true],
  ['memories on a phone', STILL['graph of memories'], true],
  ['objects on a phone', STILL.objects, true],
] as const)
  test(`${name}: the words inside fade first, and nothing jumps`, async () => {
    const { page, wrong, go, close } = await still(browser, dist, phone ? { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true } : { viewport: { width: 1600, height: 900 } }, 'dark')
    try {
      await page.addInitScript(note)
      await go(address)
      await page.waitForTimeout(900)
      const frames = await page.locator('canvas[role=application]').evaluate(async (canvas) => {
        const own = window as unknown as { frames: Frame[] }
        const { x, y, width, height } = canvas.getBoundingClientRect()
        const turn = async (deltaY: number) => {
          canvas.dispatchEvent(new WheelEvent('wheel', { deltaY, clientX: x + width / 2, clientY: y + height / 2, cancelable: true }))
          await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
        }
        for (let n = 0; n < 6; n++) await turn(-400)
        own.frames.length = 0
        // Each step is 3 of 100 smaller than the one before.
        for (let n = 0; n < 150; n++) await turn(19)
        return own.frames
      })
      const seen = frames.filter(({ boxes }) => boxes)
      const sizes = seen.map(({ k }) => k)
      assert.ok(Math.max(...sizes) > 1.2 && Math.min(...sizes) < 0.06, `from ${Math.max(...sizes)} to ${Math.min(...sizes)}`)
      const font = phone ? 14 : 12.5
      assert.deepEqual(seen.filter(({ bare, k }) => bare && k * font > 0.5), [])
      assert.deepEqual(seen.filter(({ inside, beside }) => !inside && !beside), [])
      // At one wheel step (deltaY 120) from full size only the inside has faded. At two they overlap.
      assert.ok(seen.some(({ k, inside, beside }) => k > 0.82 && k < 0.86 && inside < 1 && !beside))
      assert.ok(seen.some(({ k, inside, beside }) => k > 0.66 && k < 0.7 && inside > 0 && beside > 0))
      assert.ok(seen.some(({ inside, beside }) => !inside && beside === 1))
      const down = seen.toSorted((a, b) => b.k - a.k)
      for (const [n, one] of down.entries()) {
        if (!n) continue
        const before = down[n - 1]
        assert.ok(one.inside <= before.inside + 1e-6 && before.inside - one.inside < 0.05, `in the box, ${before.k} to ${one.k}: ${before.inside} to ${one.inside}`)
        assert.ok(one.inside < 0.91 || !one.beside, `too soon at ${one.k}: ${one.inside} and ${one.beside}`)
        // How many there is room for differs, how strong they are does not jump.
        if (one.beside && before.beside) assert.ok(one.beside >= before.beside && one.beside - before.beside < 0.08, `beside, ${before.k} to ${one.k}: ${before.beside} to ${one.beside}`)
      }
      assert.deepEqual(wrong, [])
    } finally {
      await close()
    }
  })
