// How cards are dragged, looked at in each drawn frame: the held one is where the hand is, the others go straight to one
// place for each place it would land in, and the way back brings the same picture. Agents write meanwhile, as they do.
import assert from 'node:assert/strict'
import { appendFileSync } from 'node:fs'
import { after, before, test } from 'node:test'
import type { CDPSession, Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

type Box = [x: number, y: number, w: number, h: number]
type Frame = { pointer: [number, number] | null; cards: Record<string, Box>; landing: string }
type Point = [x: number, y: number]

/** In the page: writes down each frame until it is asked for them. */
function watch() {
  const own = window as unknown as { frames: Frame[]; pointer: Point | null }
  own.frames = []
  own.pointer = null
  for (const type of ['pointerdown', 'pointermove'] as const)
    addEventListener(type, (event) => (own.pointer = [event.clientX, event.clientY]), true)
  const box = (element: Element): Box => {
    const { x, y, width, height } = (element.querySelector(':scope > .sheet') ?? element).getBoundingClientRect()
    return [x, y, width, height]
  }
  const look = () => {
    const cards = Object.fromEntries([...document.querySelectorAll('.tile')].map((tile) => [tile.classList[1], box(tile)]))
    const landing = document.querySelector<HTMLElement>('.landing')?.style.gridArea ?? ''
    own.frames.push({ pointer: own.pointer, cards, landing })
    requestAnimationFrame(look)
  }
  look()
}
const taken = (page: Page) => page.evaluate(() => {
  const own = window as unknown as { frames: Frame[] }
  return own.frames.splice(0)
})
const drawn = (page: Page) => page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))

async function hand(page: Page, touch: boolean) {
  const cdp: CDPSession = await page.context().newCDPSession(page)
  const finger = (type: string, touchPoints: object[]) => cdp.send('Input.dispatchTouchEvent', { type: type as 'touchStart', touchPoints: touchPoints as { x: number; y: number }[] })
  let at: Point = [0, 0]
  return {
    async down(selector: string) {
      const box = (await page.locator(selector).boundingBox())!
      at = [box.x + 22, box.y + 22]
      if (touch) await finger('touchStart', [{ x: at[0], y: at[1] }])
      else await page.mouse.move(...at).then(() => page.mouse.down())
    },
    async move(dx: number, dy: number, steps = 60) {
      const from = at
      for (let n = 1; n <= steps; n++) {
        at = [from[0] + (n * dx) / steps, from[1] + (n * dy) / steps]
        if (touch) await finger('touchMove', [{ x: at[0], y: at[1] }])
        else await page.mouse.move(...at)
      }
      await drawn(page)
    },
    up: () => (touch ? finger('touchEnd', []) : page.mouse.up()),
  }
}

async function arranging(name: string, viewport: { width: number; height: number }, more: { hasTouch?: boolean; reducedMotion?: 'reduce' } = {}) {
  const context = await site.browser.newContext({ viewport, ...more })
  const page = await context.newPage()
  page.setDefaultTimeout(8000)
  await page.addInitScript(watch)
  const id = [...name].map((letter) => letter.charCodeAt(0).toString(16)).join('')
  const saved = await page.request.post(`${site.url}api/boards/change`, { data: { board: { id, name } } })
  assert.ok(saved.ok(), await saved.text())
  await page.goto(`${site.url}#/board/${id}`)
  await page.locator('.waiting .question').waitFor()
  await page.getByRole('button', { name: 'Arrange', exact: true }).click()
  await page.locator('.tile .move').first().waitFor()
  await rest(page)
  await taken(page)
  return { page, context }
}
const rest = (page: Page) => page.waitForFunction(() => document.getAnimations().every((one) => one.playState !== 'running'))
const now = async (page: Page) => (await rest(page), await taken(page), await drawn(page), (await taken(page)).at(-1)!.cards)

function near(a: Record<string, Box>, b: Record<string, Box>, says: string) {
  for (const name of Object.keys(a)) a[name].forEach((value, n) => assert.ok(Math.abs(value - b[name][n]) < 0.6, `${says}: ${name} ${a[name]} and ${b[name]}`))
}
/** How far the held card, or its corner, was from where the hand had it, at most. */
function slip(frames: Frame[], held: string, corner: boolean) {
  const spot = ({ cards }: Frame) => (corner ? [cards[held][0] + cards[held][2], cards[held][1] + cards[held][3]] : cards[held])
  const [first] = frames
  return Math.max(...frames.map((frame) => Math.hypot(...[0, 1].map((n) => spot(frame)[n] - spot(first)[n] - frame.pointer![n] + first.pointer![n]))))
}
/** Whoever moves while the landing place stays the same comes nearer to where it ends in each frame. */
function straight(frames: Frame[], held: string) {
  let from = 0
  for (let n = 1; n <= frames.length; n++) {
    if (n < frames.length && frames[n].landing === frames[from].landing) continue
    const part = frames.slice(from, n)
    for (const name of Object.keys(part[0].cards)) if (name !== held) {
      const left = part.map(({ cards }) => Math.hypot(...cards[name].map((value, k) => value - part.at(-1)!.cards[name][k])))
      left.forEach((far, k) => assert.ok(!k || far <= left[k - 1] + 0.6, `${name} turns round while the held card would land at ${part[0].landing}`))
    }
    from = n
  }
}

for (const [shape, viewport, way, corner] of [
  ['wide', { width: 2560, height: 720 }, [1300, 260], [420, -160]],
  ['tall', { width: 1080, height: 1920 }, [140, 1100], [300, 260]],
] as const)
  for (const touch of [false, true])
    test(`${shape}, by ${touch ? 'finger' : 'mouse'}: the held card and its corner stay with the hand, the others go straight, and the way back undoes all`, async () => {
      const { page, context } = await arranging(`${shape} ${touch}`, viewport, { hasTouch: touch })
      const { live } = await (await page.request.get(`${site.url}api/agents?live=true`)).json()
      const file = live.find((one: { file: string; doing: { questions?: string[] }[] }) => one.file.includes('.claude') && !one.doing.some((step) => step.questions)).file
      let n = 0
      const writes = setInterval(() => appendFileSync(file, `${JSON.stringify({ type: 'assistant', uuid: `drag${touch}${shape}${n}`, timestamp: new Date().toISOString(), message: { id: `drag${n++}`, role: 'assistant', content: [{ type: 'text', text: `Plank ${n} is laid.` }] } })}\n`), 250)
      try {
        const { down, move, up } = await hand(page, touch)
        const start = await now(page)
        for (const [held, handle, [dx, dy]] of [['waiting', '.move', way], ['crew', '.resize', corner]] as const) {
          await down(`.${held} ${handle}`)
          await drawn(page)
          await taken(page)
          await move(dx, dy)
          await rest(page)
          await move(-dx, -dy)
          await rest(page)
          const frames = await taken(page)
          assert.ok(slip(frames, held, handle === '.resize') < 1, `${held} is ${slip(frames, held, handle === '.resize')} points off the hand`)
          straight(frames, held)
          assert.ok(new Set(frames.map(({ landing }) => landing)).size > 1, 'it would land in more than one place on its way')
          await up()
          near(await now(page), start, 'after the way back')
        }
        // Let go of elsewhere, it goes there in one movement and lies in the outline.
        await down('.waiting .move')
        await move(way[0], way[1])
        const landing = await page.locator('.landing').boundingBox()
        await taken(page)
        await up()
        await rest(page)
        const settling = await taken(page)
        straight(settling.map((frame) => ({ ...frame, landing: '' })), '')
        assert.deepEqual(await page.locator('.tile.waiting').boundingBox(), landing)
      } finally {
        clearInterval(writes)
        await context.close()
      }
    })

test('Escape puts back what is in the hand, and only the next one ends arranging', async () => {
  const { page, context } = await arranging('Escape', { width: 2560, height: 720 })
  try {
    const { down, move, up } = await hand(page, false)
    const start = await now(page)
    await down('.waiting .move')
    await move(700, 0, 12)
    await page.keyboard.press('Escape')
    near(await now(page), start, 'after Escape')
    await move(300, 0, 4)
    await up()
    near(await now(page), start, 'what is moved and let go of after it counts no more')
    // The same with the keys: the steps of one card are one movement.
    await page.locator('.crew .move').focus()
    await page.keyboard.press('ArrowRight')
    const one = await now(page)
    assert.ok(one.crew[0] > start.crew[0] + 100)
    await page.keyboard.press('ArrowRight')
    await page.keyboard.press('ArrowLeft')
    near(await now(page), one, 'a step on and one back')
    await page.keyboard.press('Escape')
    near(await now(page), start, 'after Escape by key')
    await page.keyboard.press('Escape')
    await page.getByRole('button', { name: 'Arrange', exact: true }).waitFor()
  } finally {
    await context.close()
  }
})

test('a card can be taken up again while it still settles, and does not jump', async () => {
  const { page, context } = await arranging('Again', { width: 2560, height: 720 })
  try {
    const { down, move, up } = await hand(page, false)
    await down('.waiting .move')
    await move(700, 100, 12)
    await up()
    await page.evaluate(() => {
      for (const settles of document.querySelector('.waiting .sheet')!.getAnimations()) {
        settles.pause()
        settles.currentTime = 40
      }
    })
    const between = (await page.locator('.waiting .sheet').boundingBox())!
    await down('.waiting .move')
    await drawn(page)
    assert.equal(await page.locator('.waiting.held').count(), 1, 'it lies above the others until it is settled')
    const held = (await page.locator('.waiting .sheet').boundingBox())!
    near({ held: [held.x, held.y, held.width, held.height] }, { held: [between.x, between.y, between.width, between.height] }, 'taken up on its way')
    await up()
    await rest(page)
    // The same with its corner: taken up and let go of on the spot, the card goes on to where it was going.
    await down('.queue .move')
    await move(600, 0, 12)
    await up()
    await page.evaluate(() => {
      for (const settles of document.querySelector('.queue .sheet')!.getAnimations()) {
        settles.pause()
        settles.currentTime = 40
      }
    })
    const place = await page.locator('.tile.queue').boundingBox()
    await down('.queue .resize')
    await move(1, 1, 2)
    await up()
    await rest(page)
    assert.deepEqual(await page.locator('.tile.queue').boundingBox(), place)
  } finally {
    await context.close()
  }
})

test('with less movement asked for, the others are in their new places at once', async () => {
  const { page, context } = await arranging('Still', { width: 2560, height: 720 }, { reducedMotion: 'reduce' })
  try {
    const { down, move, up } = await hand(page, false)
    await down('.waiting .move')
    await drawn(page)
    await taken(page)
    await move(1300, 0)
    const frames = await taken(page)
    assert.ok(slip(frames, 'waiting', false) < 1)
    const places = new Map<string, string>()
    for (const { landing, cards } of frames) {
      const others = JSON.stringify([cards.crew, cards.queue, cards.day, cards.load])
      assert.equal(places.get(landing) ?? others, others, 'one picture for each landing place')
      places.set(landing, others)
    }
    assert.ok(places.size > 1)
    await up()
  } finally {
    await context.close()
  }
})
