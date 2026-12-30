// A page on data that stands still and is as much as in real work: always the same moment, and the same answers to all that
// a page asks. No praetorium runs for it; the pages come from the folder they were built into.
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Browser, BrowserContextOptions, Page } from 'playwright-core'
import { many, wholeOf } from './many.ts'

export const NOW = new Date(2026, 2, 17, 14, 32).getTime()
const [MINUTE, HOUR, DAY] = [60_000, 3_600_000, 86_400_000]

const TITLES = ['Spring at the ticket office', 'Fares for groups of ten and more, also when children are among them', 'Signs read aloud', 'Repairs of the northern pier before the winter storms begin', 'Boards that show the next crossings', 'Refunds on the day a crossing is cancelled', 'Night watch', 'Reads the rules on refunds', 'Counts the cars at the barrier', 'Paints the numbers on the bollards']
const COMMANDS = ['cargo test fares --release', 'rg -n "refund" src/tickets', 'Get-Content D:/harbour/results/2026-03-17/repairs/northern-pier/last-run.log -Tail 40', 'sleep 240; tail -5 build.log', 'git log --oneline -12']
const MEMORIES = ['Tickets are never sold for a ferry that has left. A clock that is wrong is a clock to be put right, not a reason to sell.', 'A visitor is asked for each thing once. What is known already is not asked again, at no counter and by no machine.', 'Money is given back the way it came, and within a day.', 'A sign has five words at most and is read from ten steps away.', 'Ten people or more are a group, children counted like adults.', 'No pier is closed while a ferry is on its way to it, whatever the timetable says about that hour of the day.']
const APPS = [['claude', 'claude', 'claude-opus-5-6'], ['claude', 'claude-night', 'claude-sonnet-5-6'], ['codex', 'codex', 'gpt-6.3-astra'], ['antigravity', 'antigravity-cli', 'gemini-4-helium-pro']] as const
const of = <T>(all: readonly T[], n: number) => all[((n % all.length) + all.length) % all.length]
const some = (n: number) => ((n * 7919 + 104_729) % 1009) / 1009

export const items = many(NOW)
const open = items.filter((item) => item.state === 'open' && item.kind !== 'epic')
const claimed = items.filter((item) => item.state === 'claimed')
const agentId = (n: number) => (n === 0 ? '0a1b2c3d-0000-4000-8000-000000000001' : `0a1b2c3d-0000-4000-8000-${String(n + 1).padStart(12, '0')}`)
claimed.forEach((item, n) => (item.holder = `claude-code/claude-opus-5-6/${agentId(n * 2)} since 2026-03-17 0${n % 9}:12`))
// Some were finished today, as on any day.
items.filter((item) => item.state === 'completed').slice(-14).forEach((item, n) => (item.states = [item.states[0], [NOW - n * 41 * MINUTE, 'completed']]))
const memories = Array.from({ length: 420 }, (_, n) => ({ id: `t-${(46_656 + n * 131).toString(36).slice(-3).padStart(3, 'a')}${String(n % 100).padStart(2, '0')}`, place: n % 9 === 0 ? 'global' : 'harbour', text: `${of(MEMORIES, n)}\nSaid at the pier, number ${n + 1}.`, near: null }))
items.forEach((item, n) => n % 3 === 0 && (item.memories = [of(memories, n * 5).id, of(memories, n * 11 + 3).id]))
const links = Object.fromEntries(memories.flatMap(({ id }, n) => (n % 3 ? [] : [[id, [of(memories, n + 7).id, of(memories, n * 3 + 2).id]]])))

function agent(n: number, live: boolean) {
  const [app, account, model] = of(APPS, n)
  const state = !live ? 'ended' : n < 9 ? 'running' : n < 15 ? 'idle' : 'unknown'
  const started = live ? NOW - (30 + n * 47) * MINUTE : NOW - (4 + n * 3) * HOUR
  const doing = state === 'running' && n % 3 !== 2 ? [{ id: `d${n}`, tool: of(['Bash', 'PowerShell', 'Agent'], n), text: of(COMMANDS, n), note: of(['Runs the tests of the fares', null, 'Reads what the last run said'], n), at: NOW - (n * n * 3 + 1) * MINUTE }] : []
  return {
    id: agentId(live ? n : n + 100), app, account, sub: n % 4 === 1, parent: live && n % 4 === 1 ? agentId(n - 1) : null, name: n % 7 === 6 ? null : of(TITLES, n), role: n % 4 === 1 ? 'worker' : null, model, project: 'harbour', cwd: 'D:/harbour/worktrees/fares',
    prompt: `${of(TITLES, n)}: do what the task says, look at the timetable first, and tell what you found.`, latest: `${of(TITLES, n + 3)}, and then go on with the pier.`, started, updated: live ? NOW - n * n * 40_000 - 9000 : started + 90 * MINUTE, state,
    why: state === 'running' ? 'Its program runs and says it is busy' : state === 'idle' ? 'Its program runs and waits for a message' : state === 'ended' ? 'Its program is gone' : 'Its program holds the conversation open, but whether it works is not recorded', calls: (n * 37) % 400, children: n % 4 ? 0 : 3, ended: 0, file: 'D:/harbour/.claude/projects/harbour/session.jsonl', doing,
  }
}
const live = Array.from({ length: 17 }, (_, n) => agent(n, true))
const ended = Array.from({ length: 100 }, (_, n) => agent(n, false))
const everyone = new Map([...live, ...ended].map((one) => [one.id, one]))
const ASKED = [['pensum', 'read', { id: open[4].id }], ['tabula', 'recall', { questions: ['may a ticket be sold after the ferry has left?', 'who is asked before a pier is closed?'] }], ['forma', 'grep', { pattern: 'fn (price|refund)', path: ['D:/harbour/src'], head_limit: 40 }], ['pensum', 'comment', { id: claimed[0].id, text: 'The fares are right now for groups of ten and more; what is left is the sign at the northern pier.' }]] as const
const calls = Array.from({ length: 200 }, (_, n) => {
  const by = of(live, n * 3)
  const [tool, name, args] = of(ASKED, n)
  return { n: 9000 - n, at: NOW - n * 7 * MINUTE - 20_000, took: 40 + ((n * 977) % 9000), outcome: n % 11 === 5 ? 'failed' : n === 0 ? 'unanswered' : 'answered', tool, name, agent: by.id, app: by.app, model: by.model, by: by.name, account: by.account, project: 'harbour', sub: by.sub, line: 12, file: by.file, args: JSON.stringify(args), answer: n === 0 ? null : `${of(items, n).id} task P1: ${of(items, n).title}, open\nIt rests on ${of(memories, n).id}.` }
})
const facet = (key: 'tool' | 'name' | 'app' | 'account' | 'model' | 'project' | 'outcome') => [...Map.groupBy(calls, (call) => call[key])].map(([value, all]) => [value, all.length * 61])
const sum = (n: number) => ({ fresh: Math.round(n * 0.011), written: Math.round(n * 0.022), cached: Math.round(n * 0.963), output: Math.round(n * 0.004), answers: Math.round(n / 190_000) })
const added = (all: ReturnType<typeof sum>[]) => all.reduce((a, b) => ({ fresh: a.fresh + b.fresh, written: a.written + b.written, cached: a.cached + b.cached, output: a.output + b.output, answers: a.answers + b.answers }), sum(0))
const list = (names: [string, number][], more = 0) => ({ count: names.length + more, all: names.map(([name, n]) => ({ name, sum: sum(n) })), more: sum(more * 4e6) })
const about = ({ id, app, account, project, name, role, model, prompt, started, file }: ReturnType<typeof agent>) => ({ id, app, account, project, name, role, model, prompt, started, file })
const code = {
  notes: ['3 hits in 2 files'], base: 'D:/harbour',
  files: ['src/tickets/refunds/on_the_day_of_the_crossing.rs', 'src/tickets.rs'].map((path) => ({ path, parts: [{ name: 'tickets::price_of_a_group', from: 41, to: 46, lines: ['/// What a group pays, children counted like adults.', 'pub fn price_of_a_group(adults: u32, children: u32, day: &Timetable) -> Result<u32, Refusal> {', '    let whole = adults * 900 + children * 450;', '    if adults + children >= 10 { Ok(whole * 8 / 10) } else { Err(Refusal::NoGroup(adults + children)) }', '}'].map((text, k) => ({ number: 41 + k, hit: k === 1, text })), told: [{ says: 'called by 2', sites: [{ path: 'src/refunds.rs', from: 3, to: 9, name: 'refunds::give_back_what_was_paid', at: '4', how: null }, { path: 'src/kiosk.rs', from: 80, to: 96, name: 'kiosk::sell', at: '88,91', how: null }], more: [] }, { says: 'calls 1', sites: [{ path: 'src/timetable.rs', from: 12, to: 20, name: 'timetable::of_day', at: null, how: null }], more: [] }, { says: 'a change reaches 6 functions: src 4, tests 2', sites: [], more: [] }] }] })),
  rest: [],
}
const span = (until: number, used: number, name = 'All models', minutes = 10_080) => ({ name, minutes, used, until: NOW + until, plan: 'max', at: NOW - 3 * MINUTE, about: null })

/** The answer to a path of the program, or nothing when it is none. */
function answer(path: string, asked: URLSearchParams): unknown {
  const [what, id] = [path.split('/')[0], decodeURIComponent(path.slice(path.indexOf('/') + 1))]
  switch (what) {
    case 'state': return { tools: ['pensum', 'tabula', 'forma'].map((name) => ({ name, url: 'http://127.0.0.1/mcp' })), homes: APPS.map(([app, account]) => ({ app, account, path: `C:/Users/harbour/.${account}` })), reading: { done: 0, total: 0 }, ready: 1, wrong: [], data: 'D:/harbour/praetorium' }
    case 'tasks': return { ready: true, away: null, since: null, projects: ['harbour'], held_by_all: { harbour: [memories[1].id, memories[2].id] }, items, unread: 0 }
    case 'task': return { ...wholeOf(items, id), memories: items.find((item) => item.id === id)!.memories, comments: [{ at: '2026-03-16 09:12Z', who: `claude-code/claude-opus-5-6/${agentId(0)}`, text: `It waits for the sign at the northern pier, see ${open[3].id}. The last run is in D:/harbour/results/2026-03-16/repairs/northern-pier/last-run.log.` }], history: [{ at: '2026-03-14 08:00Z', who: `claude-code/claude-opus-5-6/${agentId(0)}`, text: 'created ->task' }, { at: '2026-03-16 09:00Z', who: `claude-code/claude-opus-5-6/${agentId(2)}`, text: 'priority 2 ->1' }] }
    case 'memories': return id === 'find' ? memories.slice(0, 30).map((memory, n) => ({ ...memory, near: 0.9 - n / 50 })) : { ready: true, away: null, since: null, all: memories, links, unread: 0 }
    case 'memory': { const memory = memories.find((one) => one.id === id)!; return { memory, created: '2026-03-02T09:00:00Z', source: 'said by the harbour master at the pier, 2 March 2026', links: (links[id] ?? []).map((id) => memories.find((one) => one.id === id)), history: [{ at: '2026-03-02T09:00:00Z', what: 'saved', old_text: null }, { at: '2026-03-09T09:00:00Z', what: 'changed | the harbour master made it shorter', old_text: `${memory.text} It was longer once.` }], gone: null, newer: null } }
    case 'claims': return claimed.map((item, n) => ({ id: item.id, holder: agentId(n * 2), state: live[n * 2]?.state ?? 'ended', seen: NOW - n * 17 * MINUTE, named: n % 4 === 3 ? null : NOW - (n * n * 23 + 4) * MINUTE, call: 9000 }))
    case 'roots': return ['D:/harbour', 'D:/lighthouse']
    case 'strip': return Array.from({ length: 5200 }, (_, n) => [NOW - Math.floor(((5200 - n) / 5200) ** 2 * 30 * DAY), of(['pensum', 'tabula', 'forma', 'forma'], n * 7), n % 71 === 0 ? 2 : 1])
    case 'agents': return { live, ended: asked.get('live') ? [] : ended, total: 1240, homes: APPS.map(([app, account], n) => ({ app, account, called: `${account}@harbour.test`, agents: 900 - n * 210, homes: [account] })), projects: [{ key: 'harbour', n: 1110 }, { key: 'lighthouse', n: 147 }], times: { from: NOW - 30 * DAY, step: Math.round((30 * DAY) / 121), counts: Array.from({ length: 121 }, (_, n) => [n, 'claude', Math.round(some(n) * 22)]) } }
    case 'agent': return { agent: everyone.get(asked.get('id')!) ?? live[0], parent: live[4], children: live.slice(1, 4) }
    case 'calls': return { total: 12_204, facets: Object.fromEntries((['tool', 'name', 'app', 'account', 'model', 'project', 'outcome'] as const).map((key) => [key, facet(key)])), times: { from: NOW - 30 * DAY, step: Math.round((30 * DAY) / 121), counts: Array.from({ length: 121 }, (_, n) => [n, 'pensum', Math.round(some(n + 9) * 240)]) }, more: false, calls: asked.get('agent') ? calls.slice(0, 12) : calls }
    case 'call': return calls.find((call) => call.n === Number(id)) ?? calls[1]
    case 'counts': return { agents: 1257, calls: 12_204, callers: 1100, started: 840, starters: 210 }
    case 'flow': return APPS.flatMap(([app, account, model], n) => [model, `${model}-mini`].flatMap((model, m) => ['pensum', 'tabula', 'forma'].map((tool, k) => ({ app, account, model, tool, count: 20 + (((n * 7 + m) * 331 + k * 157) % 1460), fresh: (n * k + m) % 30 }))))
    case 'code': return code
    case 'plugins': return { interface: 1, wrong: null, all: [] }
    case 'network': return { listen: 'loopback', wrong: null, links: [] }
    case 'load': {
      const point = (n: number) => ({ at: NOW - (240 - n) * 15_000, cpu: 55 + 40 * some(n), memory: 61 + 6 * some(n >> 4), disks: { 'C:': 30 * some(n), 'D:': 88 * some(n + 5), 'E:': 4 * some(n + 9) }, gpu: 24 * some(n + 3), agents: [31 + 20 * some(n), 22] })
      return { at: NOW - 2000, whole: { threads: 32, cpu: 87.2, memory: [66e9, 102.6e9], disks: [{ name: 'C:', busy: 17, read: 26e6, written: 12e6 }, { name: 'D:', busy: 64, read: 310e6, written: 95e6 }, { name: 'E:', busy: 0, read: 0, written: 0 }], gpu: { busy: 15.2, memory: 2.6e9 } }, agents: live.slice(0, 14).map((one, n) => ({ agent: one.id, cpu: 26 / (n + 1), memory: 7.9e9 / (n + 1), gpu: n ? 0 : 3, programs: 112 >> n || 1, most: [of(['rustc.exe', 'clang-cl.exe', 'test_runner_with_long_name.exe', 'node.exe'], n), 1 + (n % 4)], about: about(one) })), hour: Array.from({ length: 240 }, (_, n) => point(n)), untold: [] }
    }
    case 'allowances': return APPS.map(([app, account], n) => ({ app, account, homes: [account], limits: n === 0 ? [span(2 * DAY + 7 * HOUR, 42), span(3 * HOUR, 93, 'All models', 300), span(2 * DAY + 7 * HOUR, 8, 'Fable models')] : n === 1 ? [span(4 * DAY, 71), span(HOUR, 12, 'All models', 300)] : n === 2 ? [span(6 * DAY, 3)] : [span(5 * DAY, 0.4, 'Gemini Models'), span(2 * HOUR, 0, 'Claude and GPT models', 300)], why: null }))
    case 'used': {
      const days = asked.get('days')!.split(',').map(Number)
      const byDay = days.map((at, d) => ({ at, of: APPS.map(([app, account], n) => ({ name: `${app}/${account}`, sum: sum(d < 4 ? 0 : (3.1e9 * (0.3 + some(d * 3 + n))) / (1 + n * n * 3)) })) }))
      const whole = added(byDay.slice(-7).flatMap((day) => day.of.map((one) => one.sum)))
      return { whole, first: days[4], days: byDay, account: list(APPS.map(([app, account], n) => [`${app}/${account}`, 11e9 / (1 + n * n * 3)])), model: list([...new Set(live.map((one) => one.model))].map((model, n) => [model, 11e9 / (1 + n * 2)])), project: list([['harbour', 14e9], ['lighthouse', 2.1e9], ['?', 4e8]]), task: list([['?', 3e9], ...claimed.map((item, n): [string, number] => [item.id, 2.4e9 / (n + 1)])], 31), agent: { count: 214, all: live.map((one, n) => ({ name: one.id, sum: sum(3e9 / (n + 1)), about: about(one) })), more: sum(9e8) } }
    }
    case 'search': return { tasks: open.slice(0, 6), memories: memories.slice(0, 6), agents: live.slice(0, 6), calls: calls.slice(0, 6) }[id]
    case 'spoken': return id === 'names' ? [] : []
  }
}

const KINDS: Record<string, string> = { html: 'text/html', js: 'text/javascript', css: 'text/css', svg: 'image/svg+xml', woff2: 'font/woff2', txt: 'text/plain' }
/** Opens the pages that lie in `dist`, at an address within them. */
export async function still(browser: Browser, dist: string, options: BrowserContextOptions, theme: 'light' | 'dark', from = 'http://harbour.test/') {
  const context = await browser.newContext({ reducedMotion: 'reduce', ...options })
  const page = await context.newPage()
  const wrong: string[] = []
  page.on('pageerror', (e) => wrong.push(e.message))
  await page.clock.setFixedTime(NOW)
  await page.addInitScript((theme) => {
    // The clock stands, and by it a page tells one place it was at from another: nothing is kept from the page before.
    if (location.host) localStorage.setItem('light-or-dark', theme), sessionStorage.clear()
    // Nothing is new here, and the line stays open.
    window.EventSource = class extends EventTarget { onopen?: () => void; close() {}; constructor() { super(); setTimeout(() => this.onopen?.()) } } as unknown as typeof EventSource
  }, theme)
  await page.route('**/*', (route) => {
    const { pathname, searchParams } = new URL(route.request().url())
    if (pathname.startsWith('/api/')) {
      const said = answer(pathname.slice(5), searchParams)
      return said === undefined ? (wrong.push(`${pathname} is asked and not known here`), route.fulfill({ status: 404, json: { error: 'unknown' } })) : route.fulfill({ json: said })
    }
    const file = join(dist, pathname === '/' ? 'index.html' : pathname)
    return existsSync(file) ? route.fulfill({ body: readFileSync(file), contentType: KINDS[file.split('.').pop()!] }) : route.fulfill({ status: 404 })
  })
  const go = async (address: string) => {
    await page.goto('about:blank')
    await page.goto(from + address)
    await page.locator('main .place > *').first().waitFor({ state: 'attached' })
    // Graph and Objects draw the first picture only after the layout worker answers.
    if (address.startsWith('#/graph?') || address.startsWith('#/objects?from=')) {
      await page.locator('.graph:not(:has(.wait)) canvas[role=application]').waitFor()
    } else await page.waitForTimeout(700)
  }
  return { page: page as Page, wrong, go, close: () => context.close() }
}

const [task, epic, memory] = [claimed[0], items.find((item) => item.kind === 'epic')!, memories[0]]
export const STILL = {
  start: '#/start', agents: '#/agents', history: '#/history', 'tasks, board': '#/tasks?project=harbour', 'tasks, tree': '#/tasks?project=harbour&as=tree',
  graph: '#/graph?project=harbour', 'graph of epics': '#/graph?project=harbour&by=place', 'graph of memories': '#/graph?by=memories&project=harbour',
  progress: '#/progress?project=harbour', objects: `#/objects?from=task:${task.id}`, 'objects, list': `#/objects?from=task:${task.id}&list=item`, memories: '#/memories', 'memories found': '#/memories?q=pier', code: '#/code?pattern=price&path=D:/harbour', usage: '#/usage',
  'a task': `#/tasks?project=harbour&way=task:${task.id}`, 'an epic': `#/tasks?project=harbour&way=task:${epic.id}`, 'a memory': `#/memories?way=memory:${memory.id}`, 'an agent': `#/agents?way=agent:${agentId(0)}`, 'a call': '#/history?way=call:8999',
  'a project': '#/tasks?project=harbour&way=project:harbour', 'a function': '#/code?pattern=price&path=D:/harbour&way=code:D:/harbour/src/tickets.rs%23price_of_a_group:41', 'a group': `#/tasks?project=harbour&way=group:task:${task.id},memory:${memory.id},project:harbour,agent:${agentId(2)}`,
}
