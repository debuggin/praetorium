// Goes over the words on a page with a real mouse, as somebody does who wants to copy them.
import type { Page } from 'playwright-core'

/** What is drawn and not written, and buttons that only switch something, chips and menus. */
export const SWITCHES = 'svg, canvas, select, textarea, input, .graph, .kinds, .loom, .command, .pill, .part, .open, .way, .copy, .menu, .states, .key'

export type Word = { text: string; kind: string; x: number; y: number; to: number }
/** The first pieces of text of each kind that can be seen on the page: `kind` says what they stand in. */
export const words = (page: Page, many = 2) =>
  page.evaluate(
    ([switches, many]) => {
      const found: Word[] = []
      const seen = new Map<string, number>()
      const top = document.querySelector('dialog[open]') ?? document.body
      const walker = document.createTreeWalker(top, NodeFilter.SHOW_TEXT)
      type Word = { text: string; kind: string; x: number; y: number; to: number }
      while (walker.nextNode()) {
        const node = walker.currentNode as Text
        const parent = node.parentElement!
        const text = node.data.trim()
        if (text.split('\n')[0].length < 3 || parent.closest(switches as string)) continue
        const range = document.createRange()
        range.setStart(node, node.data.indexOf(text))
        range.setEnd(node, node.data.indexOf(text) + text.length)
        const box = range.getClientRects()[0]
        // Near the edge a drag scrolls, and the text is no longer where it was.
        if (!box || box.width < 14 || box.bottom > innerHeight - 60) continue
        const inside = (x: number) => node.parentElement!.contains(document.elementFromPoint(x, box.y + box.height / 2))
        // A text that is cut ends where it is seen to end.
        let to = box.right
        while (to > box.x + 14 && !inside(to - 2)) to -= 8
        if (!inside(box.x + 1) || !inside(to - 2)) continue
        const name = (element: Element) => element.tagName.toLowerCase() + [...element.classList].filter((name) => !name.startsWith('svelte-')).map((name) => `.${name}`).join('')
        const holder = parent.closest('a, button, summary, label, [role=button]')
        const kind = `${parent.closest('.panel') ? 'panel ' : ''}${holder ? `${name(holder)} > ` : ''}${holder === parent ? '' : name(parent)}`
        const n = seen.get(kind) ?? 0
        if (n >= (many as number)) continue
        seen.set(kind, n + 1)
        found.push({ text, kind, x: box.x, y: box.y + box.height / 2, to })
      }
      return found
    },
    [SWITCHES, many] as const,
  )

export const selected = (page: Page) => page.evaluate(() => getSelection()!.toString())
export async function drag(page: Page, from: [number, number], to: [number, number]) {
  await page.mouse.move(...from)
  await page.mouse.down()
  await page.mouse.move((from[0] + to[0]) / 2, (from[1] + to[1]) / 2, { steps: 4 })
  await page.mouse.move(...to, { steps: 4 })
  await page.mouse.up()
}

/** Drags over every kind of text on a page. Each has to be selected, and nothing may open by it. */
export async function survey(page: Page) {
  const wrong: string[] = []
  const kinds = [...new Set((await words(page)).map(({ kind }) => kind))]
  for (const kind of kinds) {
    // The page is live: where a text stands is asked for just before.
    const word = (await words(page, 1)).find((one) => one.kind === kind)
    if (!word) continue
    const { text, x, y, to } = word
    const before = page.url()
    await drag(page, [x + 0.5, y], [to - 0.5, y])
    const got = (await selected(page)).trim()
    await page.waitForTimeout(30)
    if (got.length < Math.min(3, text.length - 1)) wrong.push(`${kind} "${text.slice(0, 40)}": selected "${got}"`)
    if (page.url() !== before) {
      wrong.push(`${kind} "${text.slice(0, 40)}": it opened`)
      await page.goto(before)
      await page.waitForTimeout(400)
    }
    await page.mouse.move(2, 2)
    await page.evaluate(() => getSelection()!.removeAllRanges())
  }
  return { kinds, wrong }
}

export const PAGES = {
  start: '#/start',
  agents: '#/agents',
  history: '#/history',
  'tasks, board': '#/tasks',
  'tasks, tree': '#/tasks?as=tree',
  graph: '#/graph',
  progress: '#/progress?project=harbour',
  objects: '#/objects',
  'objects, list': '#/objects?list=item',
  memories: '#/memories',
  code: '#/code?pattern=price',
  usage: '#/usage',
  'a task': '#/tasks?way=task:p-8wq2r',
  'a finished task': '#/tasks?way=task:p-tm3hv',
  'an epic': '#/tasks?way=task:p-be115',
  'a memory': '#/memories?way=memory:t-r7fnd',
  'an agent': '#/agents?way=agent:0a1b2c3d-0000-4000-8000-000000000001',
  'a subagent, three steps in': '#/agents?way=task:p-8wq2r~memory:t-r7fnd~agent:0a1b2c3d-0000-4000-8000-000000000001/a11fare0000000001',
  'a call': '#/history?way=call:7',
  'a call that searched code': '#/history?way=call:4',
  'a project': '#/tasks?way=project:harbour',
  'a group': '#/tasks?way=group:task:p-8wq2r,memory:t-r7fnd,project:harbour,agent:0a1b2c3d-0000-7000-8000-000000000011',
}
