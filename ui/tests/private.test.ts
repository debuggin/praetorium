// The private pages: many names there have the same stand-in, and no list may take that for one and the same thing.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import { praetorium, type Praetorium } from './praetorium.ts'

let site: Praetorium
before(async () => (site = await praetorium()))
after(() => site?.stop())

const VIEWS = ['start', 'agents', 'history', 'tasks', 'graph', 'progress', 'objects', 'memories', 'code?path=/home/username&pattern=fares', 'usage', 'board']

for (const [name, options] of [['a phone', { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true }], ['a wide window', { viewport: { width: 1600, height: 900 } }]] as const)
  test(`on ${name} all views open, also when words of one's own make two projects alike`, async () => {
    const context = await site.browser.newContext(options)
    const page = await context.newPage()
    try {
      const wrong: string[] = []
      page.on('pageerror', (error) => wrong.push(`${new URL(page.url()).hash}: ${error.message}`))
      // The harbour has one project. Two whose names have the same stand-in in settings.toml are told like this.
      await page.route('**/api/tasks?*', async (route) => {
        const told = await (await route.fetch()).json()
        await route.fulfill({ json: { ...told, projects: [...told.projects, ...told.projects] } })
      })
      await page.route('**/api/used?*', async (route) => {
        const told = await (await route.fetch()).json()
        const { all } = told.project
        assert.ok(all.length, 'some project used tokens')
        await route.fulfill({ json: { ...told, project: { ...told.project, all: [...all, ...all] } } })
      })
      await page.route('**/api/calls?*', async (route) => {
        const told = await (await route.fetch()).json()
        const { project } = told.facets
        await route.fulfill({ json: { ...told, facets: { ...told.facets, project: [...project, ...project] } } })
      })
      // The records of two accounts, and the files that forma finds below them, have the same path here.
      await page.route('**/api/state?*', async (route) => {
        const told = await (await route.fetch()).json()
        await route.fulfill({ json: { ...told, wrong: Array(2).fill('/home/username/.account/broken.db could not be read') } })
      })
      const lines = [{ number: 1, text: 'fares', hit: true }]
      const file = { path: '.account/notes.md', parts: [{ name: null, from: 1, to: 1, lines, told: [] }] }
      await page.route('**/api/code?*', (route) => route.fulfill({ json: { base: '/home/username', notes: ['2 hits in 2 files'], files: [file, file], rest: [] } }))
      for (const view of VIEWS) {
        await page.goto(`${site.url}?private=1#/${view}`)
        await page.locator('main .place > *').first().waitFor()
        await page.waitForTimeout(900)
      }
      assert.deepEqual(wrong, [])
    } finally {
      await page.unrouteAll({ behavior: 'wait' })
      await context.close()
    }
  })
