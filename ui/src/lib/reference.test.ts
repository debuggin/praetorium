import assert from 'node:assert/strict'
import { test } from 'node:test'
import { group, read, write } from './reference.ts'

const session = '0a1b2c3d-0000-4000-8000-000000000001'
const known = (id: string) => (id.startsWith('p-') ? ('task' as const) : id.startsWith('t-') ? ('memory' as const) : null)

test('what is written is read again', () => {
  const agent = { id: `${session}/a77`, app: 'codex', project: 'harbour', name: 'Paint "the" boat', started: 0, file: 'C:/h/x y.jsonl' }
  const call = { agent: session, app: 'claude', project: null, tool: 'pensum', name: 'read', at: 1, line: 812, file: 'C:/h/x.jsonl' }
  const lines = [
    write.task({ id: 'p-5tb8e', project: 'harbour', title: 'Sell a ticket' }),
    write.memory({ id: 't-x2k9d', place: 'global', text: 'Never on Sundays\nBecause' }),
    write.project('harbour'),
    write.code('harbour', 'src/tickets.rs', 42, 'fn price'),
    write.agent(agent),
    write.call(call),
  ]
  const named = [
    { kind: 'task', id: 'p-5tb8e' },
    { kind: 'memory', id: 't-x2k9d' },
    { kind: 'project', id: 'harbour' },
    { kind: 'code', project: 'harbour', path: 'src/tickets.rs', line: 42, name: 'fn price' },
    { kind: 'agent', id: `${session}/a77` },
    { kind: 'call', agent: session, line: 812 },
  ]
  lines.forEach((line, n) => assert.deepEqual(read(line, () => null), [named[n]], line))
  // Pasted into a field of one line, the ends of the lines are gone.
  assert.deepEqual(read(group('things', lines).replaceAll('\n', ' '), known), named)
})

test('the first line of a group is none of its things', () => {
  const items = ['p-aaaaa', 'p-bbbbb'].map((id) => write.task({ id, project: 'harbour', title: 'It waits for p-ccccc' }))
  const text = group('items waiting for p-5tb8e', items)
  assert.equal(text.split('\n')[0], 'pensum:harbour, 2 items waiting for p-5tb8e:')
  assert.deepEqual(read(text, known).map((one) => 'id' in one && one.id), ['p-aaaaa', 'p-bbbbb'])
})

test('an id in a sentence is enough when it is known', () => {
  assert.deepEqual(read('see p-5tb8e and t-x2k9d, p-5tb8e first; not x-large', known), [{ kind: 'task', id: 'p-5tb8e' }, { kind: 'memory', id: 't-x2k9d' }])
  assert.deepEqual(read(`resume ${session} please`, known), [{ kind: 'agent', id: session }])
  assert.deepEqual(read('a well-known word', () => null), [])
  assert.deepEqual(read('p-zzzzz or pensum:harbour/p-yyyyy "Gone"', () => 'missing'), [{ kind: 'missing', id: 'p-yyyyy' }])
  assert.deepEqual(read('p-zzzzz', () => 'missing'), [{ kind: 'missing', id: 'p-zzzzz' }])
})
