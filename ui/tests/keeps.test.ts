// Nothing surprises: what one typed, filtered, chose or moved is there when one comes back to it, back closes first what
// lies on top, and a click changes only what it says. By mouse, by keys and by finger, each as far as it applies.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import type { Locator, Page } from 'playwright-core'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

const HANDS = ['mouse', 'keys', 'finger'] as const
type Hand = (typeof HANDS)[number]
const PHONE = { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true }

type At = { page: Page; use: (target: Locator) => Promise<void>; menu: (name: string) => Promise<void>; part: (name: string | RegExp) => Promise<void>; search: () => Promise<void> }
/** The page as one has it before oneself: a wide window for mouse and keys, a phone for the finger. */
async function on(hand: Hand, address: string, look: (at: At) => Promise<void>, wide = { viewport: { width: 1600, height: 900 } }, finger: object = PHONE) {
  const context = await site.browser.newContext({ reducedMotion: 'reduce', ...(hand === 'finger' ? finger : wide) })
  try {
    const page = await context.newPage()
    page.setDefaultTimeout(6000)
    const wrong: string[] = []
    page.on('pageerror', (e) => wrong.push(e.message))
    await page.goto(site.url + address)
    await page.locator('main .place > *').first().waitFor({ state: 'attached' })
    const use = async (target: Locator) => {
      if (hand === 'mouse') return target.click()
      if (hand === 'finger') return target.tap()
      await target.focus()
      await page.keyboard.press('Enter')
    }
    const phone = hand === 'finger' && finger === PHONE
    const menu = async (name: string) => {
      const link = page.getByRole('navigation', { name: 'Views' }).getByRole('link', { name })
      if (!phone || (await link.count())) return use(link)
      await use(page.getByRole('button', { name: 'More', exact: true }))
      await use(page.locator('#more').getByRole('link', { name }))
    }
    const part = async (name: string | RegExp) => {
      if (phone) await use(page.getByRole('button', { name: /^Parts of/ }))
      await use(page.locator('aside button.part').filter({ hasText: name }).first())
    }
    const search = () => (hand === 'keys' ? page.keyboard.press('Control+k') : use(page.getByRole('button', { name: /^Search/ }).first()))
    await look({ page, use, menu, part, search })
    assert.deepEqual(wrong, [])
  } finally {
    await context.close()
  }
}
const asked = (page: Page) => {
  const words = new URLSearchParams(new URL(page.url()).hash.split('?')[1])
  words.delete('way')
  return Object.fromEntries(words)
}
const view = (page: Page) => new URL(page.url()).hash.slice(2).split('?')[0]
const box = (page: Page) => page.locator('dialog[aria-label=Search]')
const typed = (page: Page) => page.getByLabel('Search tasks, memories, agents and calls')

for (const hand of HANDS) {
  test(`${hand}: 1. a text typed in Code stays when a syntax or a folder is picked, and when one goes elsewhere and back`, () =>
    on(hand, '#/code', async ({ page, menu, part }) => {
      const pattern = page.getByLabel(/^Search code by/)
      await page.waitForFunction(() => document.querySelectorAll<HTMLInputElement>('form.bar input')[1].value)
      await pattern.fill('price($A)')
      await page.getByLabel('Only files like').fill('*.rs')
      await part('Syntax of rust')
      await page.waitForURL(/lang=rust/)
      assert.equal(await pattern.inputValue(), 'price($A)')
      await part('harbour')
      assert.equal(await pattern.inputValue(), 'price($A)')
      assert.equal(await page.getByLabel('Only files like').inputValue(), '*.rs')
      await pattern.fill('fare($A)')
      await menu('Tasks')
      await page.waitForURL(/#\/tasks/)
      await menu('Code')
      await page.waitForURL(/#\/code/)
      assert.equal(await pattern.inputValue(), 'fare($A)', 'what was not yet searched for')
    }))

  test(`${hand}: 3. a click on the open view leads from an opened task to the list as it was filtered`, () =>
    on(hand, '#/tasks?project=all', async ({ page, use, menu }) => {
      await page.getByLabel('Filter tasks by title').fill('ticket')
      await page.getByLabel('Priority').selectOption('1')
      await page.waitForURL(/p=1/)
      const was = asked(page)
      assert.deepEqual([was.q, was.p, was.project], ['ticket', '1', 'all'])
      await use(page.locator('.column .task').first())
      await page.waitForURL(/way=task/)
      if (hand === 'keys') await page.keyboard.press('4')
      else await menu('Tasks')
      await page.waitForURL((url) => !url.hash.includes('way='))
      assert.deepEqual(asked(page), was)
      assert.equal(await page.getByLabel('Filter tasks by title').inputValue(), 'ticket')
      await page.locator('.column .task').first().waitFor()
    }))

  test(`${hand}: 4. each view is as one left it, with its project, and an address given from outside counts more`, () =>
    on(hand, '#/tasks?project=all&q=ticket', async ({ page, menu }) => {
      const tasks = asked(page)
      await menu('History')
      await page.waitForURL(/#\/history/)
      await page.getByLabel('Project').selectOption('harbour')
      await page.getByLabel('Filter calls by text').fill('fares')
      await page.waitForURL(/q=fares/)
      const calls = asked(page)
      // The first Escape leaves the field.
      if (hand === 'keys') await page.keyboard.press('Escape'), await page.keyboard.press('4')
      else await menu('Tasks')
      await page.waitForURL(/#\/tasks/)
      assert.deepEqual(asked(page), tasks)
      await menu('History')
      await page.waitForURL(/#\/history/)
      assert.deepEqual(asked(page), calls)
      assert.equal(await page.getByLabel('Filter calls by text').inputValue(), 'fares')
      await page.evaluate(() => void (location.hash = '#/tasks?project=harbour&q=boat'))
      await page.waitForURL(/q=boat/)
      assert.equal(await page.getByLabel('Filter tasks by title').inputValue(), 'boat')
      await page.goBack()
      await page.waitForURL(/#\/history/)
      assert.deepEqual(asked(page), calls)
      // The way to the fresh view.
      await menu('Tasks')
      await page.waitForURL(/q=boat/)
    }))

  test(`${hand}: 5. the search opened again has the last text, chosen, so that typing replaces it`, () =>
    on(hand, '#/start', async ({ page, search }) => {
      await search()
      await typed(page).fill('ticket')
      if (hand === 'keys') await page.keyboard.press('Escape')
      else if (hand === 'finger') await page.touchscreen.tap(195, 835)
      else await page.mouse.click(20, 880)
      await box(page).waitFor({ state: 'detached' })
      await search()
      await box(page).locator('.row').filter({ hasText: 'p-5tb8e' }).first().waitFor()
      assert.equal(await typed(page).inputValue(), 'ticket')
      await page.keyboard.insertText('boat')
      assert.equal(await typed(page).inputValue(), 'boat')
    }))

  test(`${hand}: 6. back closes the search, and the page behind it stays`, () =>
    on(hand, '#/start', async ({ page, menu, search, use }) => {
      await menu('Tasks')
      await page.waitForURL(/project=/)
      const at = page.url()
      await search()
      await typed(page).fill('ticket')
      await page.goBack()
      await box(page).waitFor({ state: 'detached' })
      assert.equal(page.url(), at)
      await search()
      assert.equal(await typed(page).inputValue(), 'ticket')
      // Closed by hand it leaves no step that does nothing, however often.
      await page.keyboard.press('Escape')
      await search()
      await page.keyboard.press('Escape')
      await box(page).waitFor({ state: 'detached' })
      assert.equal(page.url(), at)
      await page.goBack()
      await page.waitForURL(/#\/start/)
      await page.goForward()
      await page.waitForURL(at)
      // What is chosen in it is one step from the page behind it.
      await search()
      await use(box(page).locator('.row').filter({ hasText: 'p-5tb8e' }).first())
      await page.waitForURL(/way=task:p-5tb8e/)
      await box(page).waitFor({ state: 'detached' })
      await page.goBack()
      await page.waitForURL(at)
      assert.equal(await box(page).count(), 0)
      await page.goBack()
      await page.waitForURL(/#\/start/)
    }))

  test(`${hand}: 7. the switch in the boards menu turns, and the menu stays`, async () => {
    const id = { mouse: 'b1', keys: 'b2', finger: 'b3' }[hand]
    await on(hand, `#/board/${id}`, async ({ page, use }) => {
      assert.ok((await page.request.post(`${site.url}api/boards/change`, { data: { board: { id, name: `Mole ${id}` } } })).ok())
      await page.getByRole('heading', { name: `Mole ${id}` }).waitFor()
      const at = page.url()
      await use(page.getByRole('button', { name: 'Boards', exact: true }))
      const dialog = page.getByRole('dialog', { name: 'Boards' })
      for (const [turned, pressed] of [['On', 'true'], ['Off', 'false'], ['On', 'true']]) {
        await use(dialog.getByRole('button', { name: /^Open in main window/ }))
        await dialog.getByRole('button', { name: `Open in main window ${turned}` }).waitFor()
        assert.equal(await dialog.getByRole('button', { name: /^Open in main window/ }).getAttribute('aria-pressed'), pressed)
        assert.ok(await dialog.isVisible())
      }
      await page.goBack()
      await dialog.waitFor({ state: 'hidden' })
      assert.equal(page.url(), at)
    })
  })

  test(`${hand}: 8. the span that was chosen in History is marked, and only that`, () =>
    on(hand, '#/history', async ({ page, part }) => {
      const marked = () => page.locator('aside .line').nth(1).locator('[aria-pressed="true"]').allTextContents().then((all) => all.map((one) => one.trim()))
      assert.deepEqual(await marked(), ['All there is'])
      for (const name of ['Last hour', '24 hours', '7 days']) {
        await part(name)
        await page.locator('header.bar').getByRole('button', { name: / to now/ }).waitFor()
        assert.deepEqual(await marked(), [name])
      }
      assert.ok(await page.locator('.call').count())
      const strip = (await page.locator('.times svg').boundingBox())!
      if (hand === 'mouse') {
        await page.mouse.move(strip.x + strip.width / 2, strip.y + 20)
        await page.mouse.down()
        await page.mouse.move(strip.x + strip.width - 4, strip.y + 20)
        await page.mouse.up()
        await page.waitForURL(/since=\d/)
        assert.deepEqual(await marked(), [], 'a part drawn by hand is none of them')
      }
      await part('All there is')
      assert.deepEqual(await marked(), ['All there is'])
    }))

  test(`${hand}: 9. a click on an epic leaves the page where it is and tells its numbers there`, () =>
    on(hand, '#/progress?project=harbour', async ({ page, use }) => {
      const row = page.locator('.epic').last()
      await row.scrollIntoViewIfNeeded()
      await row.focus()
      const was = (await row.boundingBox())!.y
      const places: number[] = []
      await use(row)
      await page.waitForURL(/epic=/)
      for (let n = 0; n < 8; n++) places.push((await row.boundingBox())!.y), await page.waitForTimeout(80)
      assert.ok(places.every((y) => Math.abs(y - was) < 1.5), `${was}: ${places}`)
      const told = page.locator('.brief')
      assert.match(await told.innerText(), /finished and .* opened/)
      assert.ok(await told.evaluate((one) => one.getBoundingClientRect().top < innerHeight))
    }))
}

for (const [size, options] of [['phone', PHONE], ['phone on its side', { ...PHONE, viewport: { width: 844, height: 390 } }]] as const)
  test(`finger, ${size}: 10. back closes More and what is open in it, and the page stays`, () =>
    on('finger', '#/start', async ({ page }) => {
      const bar = page.locator('nav.bar')
      await bar.getByRole('link', { name: 'Tasks' }).tap()
      await page.waitForURL(/project=/)
      const at = page.url()
      const more = page.locator('#more')
      await bar.getByRole('button', { name: 'More' }).tap()
      await more.locator('button[popovertarget="light"]').tap()
      await page.locator('#light').waitFor()
      await page.goBack()
      await page.locator('#light').waitFor({ state: 'hidden' })
      assert.ok(await more.isVisible())
      await page.goBack()
      await more.waitFor({ state: 'hidden' })
      assert.equal(page.url(), at)
      // One step from here to there, and none for the menu.
      await bar.getByRole('button', { name: 'More' }).tap()
      await more.getByRole('link', { name: 'Memories' }).tap()
      await page.waitForURL(/#\/memories/)
      assert.equal(await more.isVisible(), false)
      await page.getByRole('button', { name: 'Parts of Memories' }).tap()
      await page.goBack()
      await page.locator('#side').waitFor({ state: 'hidden' })
      assert.equal(view(page), 'memories')
      await page.goBack()
      await page.waitForURL(at)
      assert.equal(await more.isVisible(), false)
      await page.goBack()
      await page.waitForURL(/#\/start/)
    }, undefined, options))

test('finger: 11. a tap on a limit or an account changes nothing below, and the tokens have a choice that says what it does', () =>
  on('finger', '#/usage', async ({ page }) => {
    await page.locator('.limit').first().waitFor()
    await page.locator('section.tokens .number').waitFor()
    const at = page.url()
    for (const one of ['.account .limit', '.account .name', '.account .tokens']) {
      await page.locator(one).first().tap()
      await page.waitForTimeout(100)
      assert.equal(page.url(), at, one)
    }
    const choice = page.getByLabel('Tokens of which account')
    assert.equal(await choice.locator('option:checked').innerText(), 'Tokens of all accounts')
    const name = await choice.locator('option').nth(1).innerText()
    await choice.selectOption({ index: 1 })
    await page.waitForURL(/account=/)
    assert.equal(await choice.locator('option:checked').innerText(), name)
    assert.equal(await page.locator('.account[aria-current]').count(), 1)
    await choice.selectOption({ index: 0 })
    assert.equal(page.url(), at)
  }))

test('mouse: 11. a click on a limit changes nothing, and the name of an account says what it does', () =>
  on('mouse', '#/usage', async ({ page }) => {
    await page.locator('.limit').first().waitFor()
    const at = page.url()
    await page.locator('.limit').first().click()
    assert.equal(page.url(), at)
    const name = page.locator('.account button.name').first()
    assert.match((await name.getAttribute('data-tip'))!, /Show the tokens of this account alone/)
    await name.click()
    await page.waitForURL(/account=/)
  }))

const BOARD = { viewport: { width: 1600, height: 800 } }
let made = 0
async function arranging(hand: Hand, look: (at: At & { moved: () => Promise<number>; ask: Locator; id: string }) => Promise<void>, screen?: object) {
  const id = `c${(made++).toString(16)}`
  await on(hand, '#/tasks', async (at) => {
    const { page, use } = at
    const saved = await page.request.post(`${site.url}api/boards/change`, { data: { board: { id, name: `Quay ${id}`, ...(screen && { screen }) } } })
    assert.ok(saved.ok(), await saved.text())
    await page.evaluate((id) => void (location.hash = `#/board/${id}`), id)
    await page.locator('.waiting .question').waitFor()
    await use(page.getByRole('button', { name: 'Arrange', exact: true }))
    const moved = async () => {
      const inner = screen ? page.frameLocator('iframe.shown') : page
      await inner.locator('.crew .off').waitFor()
      // Playwright does not reckon with a frame that is drawn smaller.
      if (screen) await inner.locator('.crew .off').press('Enter')
      else await use(inner.locator('.crew .off'))
      await inner.locator('.crew').waitFor({ state: 'detached' })
      return inner.locator('.tile').count()
    }
    await look({ ...at, moved, ask: page.locator('dialog[aria-label^=Leave]'), id })
  }, BOARD, { ...BOARD, hasTouch: true })
}
const arranges = (page: Page) => page.getByRole('button', { name: 'Done', exact: true })

for (const hand of HANDS)
  for (const [way, go, leads] of [
    ['Escape', ({ page }: At) => page.keyboard.press('Escape'), 'board'],
    ['the logo', ({ page, use }: At) => use(page.getByRole('link', { name: 'Start', exact: true })), 'start'],
    ['back', ({ page }: At) => page.goBack().then(() => undefined), 'board'],
    ['another address', ({ page }: At) => page.evaluate(() => void (location.hash = '#/memories')), 'memories'],
  ] as const)
    for (const screen of way === 'Escape' || way === 'back' ? [undefined, { name: 'ZenScreen', width: 1920, height: 1080 }] : [undefined])
      test(`${hand}: 2. leaving a board by ${way} while something is moved asks first${screen ? ', in an outline' : ''}`, () =>
        arranging(hand, async (at) => {
          const { page, use, moved, ask, id } = at
          const left = await moved()
          const cards = screen ? page.frameLocator('iframe.shown').locator('.tile') : page.locator('.tile')
          await go(at)
          await ask.waitFor()
          await use(ask.getByRole('button', { name: 'Go on arranging' }))
          await ask.waitFor({ state: 'detached' })
          assert.ok(await arranges(page).isVisible())
          assert.equal(await cards.count(), left, 'what was moved is as it was')
          assert.equal(view(page), `board/${id}`)
          await go(at)
          await use(ask.getByRole('button', { name: 'Discard' }))
          await ask.waitFor({ state: 'detached' })
          await arranges(page).waitFor({ state: 'detached' })
          assert.equal(view(page).split('/')[0], leads)
          if (leads === 'board') {
            await page.locator('.crew').waitFor()
            // Nothing is left on the way that does nothing.
            await page.goBack()
            await page.waitForURL(/#\/tasks/)
          } else {
            await page.goBack()
            await page.waitForURL(new RegExp(`#/board/${id}`))
            await page.locator('.crew').waitFor()
            assert.equal(await arranges(page).count(), 0)
          }
        }, screen))

test('2. saved on leaving, it is kept and one is where one wanted to go', () =>
  arranging('mouse', async ({ page, moved, ask, id }) => {
    const left = await moved()
    await page.getByRole('link', { name: 'Start', exact: true }).click()
    await ask.getByRole('button', { name: 'Save' }).click()
    await page.waitForURL(/#\/start/)
    await page.goto(`${site.url}#/board/${id}`)
    await page.locator('.waiting .question').waitFor()
    assert.equal(await page.locator('.tile').count(), left)
  }))

test('2. with nothing moved, or put back again, nobody is asked', () =>
  arranging('mouse', async ({ page, ask, id }) => {
    const arrange = page.getByRole('button', { name: 'Arrange', exact: true })
    await page.keyboard.press('Escape')
    await arrange.click()
    await page.goBack()
    await arrange.click()
    await page.locator('.crew .move').focus()
    await page.keyboard.press('ArrowRight')
    await page.keyboard.press('ArrowLeft')
    await page.getByRole('link', { name: 'Start', exact: true }).click()
    await page.waitForURL(/#\/start/)
    assert.equal(await ask.count(), 0)
    await page.goBack()
    await page.waitForURL(new RegExp(`#/board/${id}`))
    await arrange.waitFor()
  }))

test('2. a page that is closed or loaded anew while something is moved asks as browsers do', () =>
  arranging('mouse', async ({ page, moved }) => {
    let said = 0
    page.on('dialog', (dialog) => (said++, assert.equal(dialog.type(), 'beforeunload'), dialog.accept()))
    await moved()
    await page.reload()
    await page.getByRole('button', { name: 'Arrange', exact: true }).waitFor()
    assert.equal(said, 1)
    await page.reload()
    assert.equal(said, 1, 'nothing is moved now')
  }))

test('keys: Escape closes only what lies on top: a small panel first, and then the opened task', () =>
  on('keys', '#/tasks?project=harbour', async ({ page, use }) => {
    await use(page.locator('.column .task').first())
    await page.waitForURL(/way=task/)
    const at = page.url()
    await use(page.locator('button[popovertarget="light"]'))
    await page.locator('#light').waitFor()
    await page.keyboard.press('Escape')
    await page.locator('#light').waitFor({ state: 'hidden' })
    assert.equal(page.url(), at)
    await page.keyboard.press('Escape')
    await page.waitForURL((url) => !url.hash.includes('way='))
    // With nothing left to close it does nothing.
    const list = page.url()
    await page.keyboard.press('Escape')
    await page.waitForTimeout(200)
    assert.equal(page.url(), list)
  }))

test('mouse: the button for back on the mouse closes the search as well', () =>
  on('mouse', '#/start', async ({ page, menu, search }) => {
    await menu('Tasks')
    await page.waitForURL(/project=/)
    const at = page.url()
    await search()
    const cdp = await page.context().newCDPSession(page)
    for (const type of ['mousePressed', 'mouseReleased'] as const) await cdp.send('Input.dispatchMouseEvent', { type, x: 800, y: 20, button: 'back', clickCount: 1 })
    await box(page).waitFor({ state: 'detached' })
    assert.equal(page.url(), at)
  }))
