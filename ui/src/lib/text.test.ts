import assert from 'node:assert/strict'
import { test } from 'node:test'
import { certain, isReference, keyOf, settle, tokens, type Answer, type Ask } from './text.ts'

const session = '0a1b2c3d-0000-4000-8000-000000000001'
const hash = '3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b1c2d'
const known = { projects: ['harbour', 'boats-2'], names: new Map([['Signs read aloud', [`${session}/a22`]], ['p-5tb8e-2f', [session]]]) }
const code = (path: string, name: string) => `code:/h/${path}#${name}`
/** What an invented harbour has. */
const has: Record<string, Answer> = {
  'id p-5tb8e': { things: ['task:p-5tb8e'] },
  'id p-8wq2r': { things: ['task:p-8wq2r'] },
  'id t-x2k9d': { things: ['memory:t-x2k9d'] },
  'id p-zzzz9': { things: [], lost: true },
  'commit 3c4d5e6': { things: ['task:p-8wq2r'], key: hash },
  [`commit ${hash}`]: { things: ['task:p-8wq2r'], key: hash },
  'commit 7e8f9a0': { things: [], lost: true },
  'agent 0a1b2c3d': { things: [`agent:${session}`] },
  'commit 0a1b2c3d': { things: [], lost: true },
  [`agent ${session}`]: { things: [`agent:${session}`] },
  'agent Signs read aloud': { things: [`agent:${session}/a22`] },
  'agent p-5tb8e-2f': { things: [`agent:${session}`] },
  'file src/tickets.rs:42': { things: ['file:/h/src/tickets.rs:42'] },
  'file tickets.rs:42': { things: ['file:/h/src/tickets.rs:42'] },
  'file C:\\h\\notes\\log.txt': { things: ['file:C:/h/notes/log.txt'] },
  'file work/p-5tb8e/report.md': { things: ['file:/h/work/p-5tb8e/report.md'] },
  'function price': { things: [code('src/tickets.rs', 'price'), code('src/fares.rs', 'price')] },
  'function Ticket::price': { things: [code('src/tickets.rs', 'price')] },
  'function give_back': { things: [code('src/refunds.rs', 'give_back')] },
  'project harbour': { things: ['project:harbour'] },
  'project boats-2': { things: ['project:boats-2'] },
}
const answer = (ask: Ask): Answer | null => (ask.what === 'named' ? { things: ['id' in ask.named ? `${ask.named.kind}:${ask.named.id}` : 'code'] } : (has[keyOf(ask)] ?? null))
const read = (text: string) => settle(tokens(text, known), answer)
/** The words of a text that name something, each with what it leads to. */
const names = (text: string) => read(text).map(({ token, answer }) => [token.text, ...(answer.lost ? ['lost'] : answer.things)])

// Made-up reports, each with all it speaks of, counted by hand.
const reports: [string, [string, ...string[]][]][] = [
  [
    `Handed in: wt/p-5tb8e, tip 3c4d5e6 on 7e8f9a0, clean tree. p-8wq2r is done.\nShown: tests/fares 24 of 24 passed, exit 0; see src/tickets.rs:42. The rule is t-x2k9d.`,
    [['p-5tb8e', 'task:p-5tb8e'], ['3c4d5e6', 'task:p-8wq2r'], ['7e8f9a0', 'lost'], ['p-8wq2r', 'task:p-8wq2r'], ['src/tickets.rs:42', 'file:/h/src/tickets.rs:42'], ['t-x2k9d', 'memory:t-x2k9d']],
  ],
  [
    `Ticket::price() counts children twice; give_back calls it, and price(10) is too low. The price(s) at the pier are right.\n  File "tickets.rs", line 42`,
    [['Ticket::price', 'code:/h/src/tickets.rs#price'], ['give_back', 'code:/h/src/refunds.rs#give_back'], ['price', 'code:/h/src/tickets.rs#price', 'code:/h/src/fares.rs#price'], ['tickets.rs', 'file:/h/src/tickets.rs:42']],
  ],
  [
    `Signs read aloud has ended, 0a1b2c3d goes on (${session}). p-5tb8e-2f sleeps; p-zzzz9 is nowhere.`,
    [['Signs read aloud', `agent:${session}/a22`], ['0a1b2c3d', `agent:${session}`], ['p-zzzz9', 'lost']],
  ],
  [
    `The projects harbour (7) and boats-2 are open; the harbour itself is shut. See C:\\h\\notes\\log.txt and work/p-5tb8e/report.md, not work/p-8wq2r/none.md.`,
    [['harbour', 'project:harbour'], ['boats-2', 'project:boats-2'], ['C:\\h\\notes\\log.txt', 'file:C:/h/notes/log.txt'], ['work/p-5tb8e/report.md', 'file:/h/work/p-5tb8e/report.md'], ['p-8wq2r', 'task:p-8wq2r']],
  ],
  [`pensum:harbour, 2 items:\npensum:harbour/p-5tb8e "It waits for p-8wq2r"\npensum:harbour/p-8wq2r "Refund"`, [['pensum:harbour/p-5tb8e', 'task:p-5tb8e'], ['pensum:harbour/p-8wq2r', 'task:p-8wq2r']]],
]

test('all that a report speaks of is found, and nothing else', () => {
  for (const [text, all] of reports) assert.deepEqual(names(text), all)
})

test('a path keeps its drive, spaces and letters in any script', () => {
  const text = 'See "R:\\港 船\\航路.rs":6 and /tmp/東京/boats.rs:8 or café/行.ts.'
  assert.deepEqual(tokens(text, known).filter((ask) => ask.what === 'file').map(keyOf), [
    'file R:\\港 船\\航路.rs:6', 'file /tmp/東京/boats.rs:8', 'file café/行.ts',
  ])
})

test('ordinary words are left alone', () => {
  const text = `The well-known pier, 24.387 m long, e.g. in 2026-01-31 at 13:37:14.17, was defaced and/or effaced: 1234567 times, 95.6 GB. We are x-large, up-to-date.
    A test(s), http://127.0.0.1:8790/api/x.rs and https://harbour.example/src/tickets.rs:42, a@harbour.example, 0xC000000D, v1.2.3, (3 of 4), Node.js. Run it with --no-open.`
  assert.deepEqual(names(text), [])
  // Even where a word has a form that is looked for, nobody is asked about an address or a plain word.
  const asked = tokens(text, known).map(keyOf)
  assert.ok(!asked.some((one) => /example|127|defaced \w|pier|price/.test(one)), asked.join('\n'))
})

test('what is written in two ways is one thing, at the place where it comes first', () => {
  assert.deepEqual(names(`Commit 3c4d5e6 is ${hash}; p-8wq2r has it, says p-8wq2r.`), [['3c4d5e6', 'task:p-8wq2r'], ['p-8wq2r', 'task:p-8wq2r']])
})

test('nothing is named while nothing is known', () => {
  for (const [text] of reports.slice(0, 4)) assert.deepEqual(settle(tokens(text, known), () => null), [])
})

test('a short name counts only beside its file', () => {
  const [tickets, fares] = [{ path: '/h/src/tickets.rs', is_type: false }, { path: '/h/src/fares.rs', is_type: false }]
  const files = new Map([[tickets.path, new Set(['tickets.rs', 'price', 'sell_all', 'give_it_back'])], [fares.path, new Set(['sell_all', 'price'])]])
  assert.deepEqual(certain('price', [tickets, fares], files, 'In tickets.rs price() is wrong'), [tickets])
  assert.deepEqual(certain('price', [tickets, fares], files, 'price() is wrong'), [])
  assert.deepEqual(certain('sell_all', [tickets, { ...fares, path: '/h/src/boats.rs' }], files, ''), [tickets])
  assert.deepEqual(certain('give_it_back', [fares], new Map(), ''), [fares])
  assert.deepEqual(certain('Fare::price', [fares], new Map(), ''), [fares])
  assert.deepEqual(certain('TicketBox', [{ ...fares, is_type: true }], new Map(), '').length, 1)
})

test('a copied reference is told from any other text', () => {
  const agent = `codex:harbour/${session} "Paint the boat", agent, began 2026-01-01 10:00Z, written in /h/boat.jsonl`
  for (const text of [reports[4][0], 'pensum:harbour/p-5tb8e "Sell"\n', agent]) assert.ok(isReference(text), text)
  for (const text of [reports[0][0], 'p-5tb8e', 'It is done.\nAll of it.', 'see p-5tb8e and t-x2k9d', 'pensum:harbour/p-5tb8e "Sell" waits']) assert.ok(!isReference(text), text)
})

test('ten thousand signs are read at once', () => {
  const many = new Map([...Array(1500).keys()].map((n) => [`Agent number ${n} of the harbour`, [`x${n}`]]))
  const text = reports.map(([text]) => text).join('\n').repeat(20).slice(0, 10_000)
  const since = performance.now()
  const spoken = settle(tokens(text, { ...known, names: many }), answer)
  const took = performance.now() - since
  assert.ok(spoken.length > 12)
  assert.ok(took < 200, `${took} ms`)
})
