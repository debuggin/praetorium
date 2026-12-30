import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { chromium, type Browser, type Page } from 'playwright-core'
import { pagesNow } from './pages.ts'
import { still, STILL } from './still.ts'

let browser: Browser
let dist: string
before(async () => {
  dist = await pagesNow('fields')
  browser = await chromium.launch({ channel: 'chrome', headless: true })
})
after(() => browser?.close())

/** Measure the selected words with the field's own font. A native picker reserves
 * its arrow in the padding, a styled one in a flex item beside the text. */
async function check(page: Page, where: string, phone: boolean) {
  const fields = await page.locator('input:visible, select:visible, .command:visible').evaluateAll(all => {
    const pen = document.createElement('canvas').getContext('2d')!
    return all.map(el => {
      const box = el.getBoundingClientRect()
      const css = getComputedStyle(el)
      const select = el instanceof HTMLSelectElement
      const arrow = select && css.appearance === 'base-select' ? getComputedStyle(el, '::picker-icon') : null
      const text = select ? el.selectedOptions[0].text : el instanceof HTMLInputElement ? el.value || el.placeholder : ''
      pen.font = css.font
      const space = box.width - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight) -
        parseFloat(css.borderLeftWidth) - parseFloat(css.borderRightWidth) - (arrow ? parseFloat(arrow.width) + parseFloat(css.columnGap) : 0)
      const bar = el.closest('.bar')
      const buttons = bar ? [...bar.querySelectorAll('.pill, .states button')].map(b => b.getBoundingClientRect()).filter(b => b.height && b.top === box.top) : []
      return { text, space, needed: pen.measureText(text).width, height: box.height, radius: css.borderRadius, fill: css.backgroundColor,
        buttonHeights: buttons.map(b => b.height), select, appearance: css.appearance, arrow: arrow?.backgroundImage ?? css.backgroundImage }
    })
  })
  assert.ok(fields.length, where)
  for (const field of fields) {
    const why = where + ' ' + JSON.stringify(field)
    assert.equal(field.radius, '6px', why)
    assert.equal(field.height, phone ? 44 : 32, why)
    assert.ok(field.buttonHeights.every(h => h === field.height), why)
    assert.ok(field.needed <= field.space + 1, why)
    if (field.select) {
      assert.match(field.arrow, /data:image\/svg/, why)
      assert.equal(field.appearance, phone ? 'none' : 'base-select', why)
      assert.notEqual(field.fill, 'rgba(0, 0, 0, 0)', why)
    } else assert.equal(field.fill, 'rgba(0, 0, 0, 0)', why)
  }
}

for (const [width, height] of [[1920, 1080], [390, 844], [360, 800]])
  for (const theme of ['dark', 'light'] as const)
    test(`${width} ${theme}: the same fields on every view and in dialogs`, async () => {
      const phone = width < 1920
      const { page, go, wrong, close } = await still(browser, dist, { viewport: { width, height }, colorScheme: theme, hasTouch: phone, isMobile: phone }, theme, 'http://127.0.0.1/')
      try {
        await page.route('**/api/boards', route => route.fulfill({ json: { boards: [{ id: 'aa', name: 'Harbour', cards: null, shelf: [] }] } }))
        for (const name of ['tasks, board', 'agents', 'history', 'graph', 'objects, list', 'progress', 'memories', 'code', 'usage'] as const) {
          await go(STILL[name])
          if (phone && (name === 'graph' || name === 'objects, list')) await page.locator('[popovertarget=side]').tap()
          await check(page, name, phone)
          if (phone && name === 'tasks, board') {
            const project = page.getByLabel('Project', { exact: true })
            // The tap opens the native picker on mousedown. On Mac it can close before tap() returns.
            await project.evaluate(el => el.addEventListener('mouseup', () => {
              el.setAttribute('data-opened', String(el.matches(':open')))
            }, { once: true }))
            await project.tap()
            assert.equal(await project.getAttribute('data-opened'), 'true')
            await page.keyboard.press('Escape')
          }
          await page.locator('select:visible').evaluateAll(all => {
            for (const el of all as HTMLSelectElement[]) {
              const pen = document.createElement('canvas').getContext('2d')!
              pen.font = getComputedStyle(el).font
              const widest = [...el.options].sort((a, b) => pen.measureText(b.text).width - pen.measureText(a.text).width)[0]
              el.selectedIndex = widest.index
            }
          })
          await check(page, name, phone)
          if (name === 'tasks, board') {
            await page.locator('.bar .pin').first().click()
            await check(page, 'pin', phone)
            await page.keyboard.press('Escape')
            await page.keyboard.press('ControlOrMeta+k')
            await page.locator('dialog input').first().waitFor()
            await check(page, 'search', phone)
          }
        }
        await go('#/board/aa')
        await page.getByRole('button', { name: 'Boards', exact: true }).click()
        await page.getByRole('button', { name: 'New board' }).click()
        await check(page, 'boards', phone)
        await page.keyboard.press('Escape')
        await page.getByRole('button', { name: 'Arrange', exact: true }).click()
        await page.locator('[popovertarget=size]').click()
        await check(page, 'size', phone)
        assert.deepEqual(wrong, [])
      } finally {
        await close()
      }
    })

test('Memories has room for a question', async () => {
  const { page, go, close } = await still(browser, dist, { viewport: { width: 1920, height: 1080 } }, 'dark')
  try {
    await go(STILL.memories)
    const field = page.getByPlaceholder('Search memories by meaning')
    await field.fill('can somebody get their money back')
    await check(page, 'Memories', false)
  } finally {
    await close()
  }
})

test('picker takes the keyboard, dismisses outside, and opens upwards with room to scroll', async () => {
  const { page, go, close } = await still(browser, dist, { viewport: { width: 1920, height: 1080 } }, 'dark')
  try {
    await go(STILL['tasks, board'])
    const priority = page.getByLabel('Priority', { exact: true })
    await priority.click()
    const bounds = await priority.boundingBox()
    const row = await priority.locator('option').first().boundingBox()
    assert.ok(row && bounds && row.y >= bounds.y + bounds.height && row.width >= bounds.width)
    await page.keyboard.press('ArrowDown')
    await page.keyboard.press('Enter')
    assert.equal(await priority.inputValue(), '0')
    await priority.click()
    await page.keyboard.press('2')
    await page.keyboard.press('Enter')
    assert.equal(await priority.inputValue(), '2')
    await priority.click()
    await page.keyboard.press('ArrowDown')
    await page.keyboard.press('Escape')
    assert.equal(await priority.inputValue(), '2')
    assert.equal(await page.locator('select:open').count(), 0)
    await priority.click()
    await page.mouse.click(1, 1)
    assert.equal(await page.locator('select:open').count(), 0)

    // Plugins add native controls to the page without a Svelte component.
    await page.evaluate(() => {
      const list = document.body.appendChild(document.createElement('select'))
      list.className = 'field'
      list.style.cssText = 'position:fixed;bottom:0;left:0'
      for (let i = 0; i < innerHeight; i++) list.add(new Option('Pier ' + i))
      list.add(new Option('Winter storage'))
    })
    const list = page.locator('body > select')
    await list.click()
    const top = await list.locator('option').first().boundingBox()
    assert.ok(top && top.y < (await list.boundingBox())!.y)
    await page.keyboard.press('w')
    await page.keyboard.press('Enter')
    assert.equal(await list.inputValue(), 'Winter storage')
  } finally {
    await close()
  }
})
