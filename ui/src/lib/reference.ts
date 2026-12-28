// The one form in which a thing is named outside of praetorium: written when it is copied, read when it is pasted into
// the search. It is plain text: a person reads it, and an agent finds the thing with the tools it has.
//
//   pensum:harbour/p-5tb8e "Sell a ticket in one step"
//   tabula:global/t-x2k9d "Tickets are never sold for a day that is over"
//   forma:harbour/src/tickets.rs:42 "fn price"
//   codex:harbour/<session> "Paint the boat", agent, began 2026-01-01 10:00Z, written in <file>
//   codex:harbour/<session>:812 "pensum read", call of 2026-01-01 10:00:07Z, written in <file>:812

export type Named =
  | { kind: 'task' | 'memory' | 'project' | 'agent'; id: string }
  /** An id of a known form that nothing here has. */
  | { kind: 'missing'; id: string }
  | { kind: 'call'; agent: string; line: number }
  | { kind: 'code'; project: string; path: string; line: number | null; name: string }

const LONGEST = 90
export function quoted(text: string | null | undefined) {
  const line = (text ?? '').trim().split('\n')[0].replace(/\s+/g, ' ').replaceAll('"', "'")
  return `"${line.length > LONGEST ? `${line.slice(0, LONGEST).trimEnd()}...` : line}"`
}
const time = (at: number | null, seconds = false) => (at ? `${new Date(at).toISOString().slice(0, seconds ? 19 : 16).replace('T', ' ')}Z` : 'at an unknown time')

export const write = {
  task: (item: { id: string; project: string; title: string }) => `pensum:${item.project}/${item.id} ${quoted(item.title)}`,
  memory: (memory: { id: string; place: string; text: string }) => `tabula:${memory.place}/${memory.id} ${quoted(memory.text)}`,
  project: (name: string) => `pensum:${name} "the whole project"`,
  code: (project: string, path: string, line: number | null, name: string) => `forma:${project}/${path}${line ? `:${line}` : ''} ${quoted(name)}`,
  agent: (agent: { id: string; app: string; project: string | null; name: string | null; prompt?: string | null; started: number | null; file?: string | null }) =>
    `${agent.app}:${agent.project ?? 'unknown'}/${agent.id} ${quoted(agent.name ?? agent.prompt)}, agent, began ${time(agent.started)}${agent.file ? `, written in ${agent.file}` : ''}`,
  call: (call: { agent: string; app: string; project: string | null; tool: string; name: string; at: number; line: number | null; file?: string | null }) =>
    `${call.app}:${call.project ?? 'unknown'}/${call.agent}${call.line === null ? '' : `:${call.line}`} ${quoted(`${call.tool} ${call.name}`)}, call of ${time(call.at, true)}${call.file ? `, written in ${call.file}${call.line === null ? '' : call.file.endsWith('.db') ? `, step ${call.line}` : `:${call.line}`}` : ''}`,
}

/** A group: a line that says what it is and how many, then a line for each. `says` goes on after the number. */
export function group(says: string, lines: string[]) {
  const places = new Set(lines.map((line) => line.match(/^[a-z]+:[^/"]+(?=\/)/)?.[0]))
  const place = places.size === 1 ? [...places][0] : undefined
  return `${place ? `${place}, ` : ''}${lines.length} ${says}:\n${lines.join('\n')}`
}

const forms: [RegExp, (found: RegExpMatchArray) => Named][] = [
  [/\bpensum:[^/\n"]+\/([a-z]+-[a-z0-9]{4,})/g, ([, id]) => ({ kind: 'task', id })],
  [/\btabula:[^/\n"]+\/([a-z]+-[a-z0-9]{4,})/g, ([, id]) => ({ kind: 'memory', id })],
  [/\bpensum:([^/\n",:]+) "the whole project"/g, ([, id]) => ({ kind: 'project', id })],
  [/\bforma:([^/\n"]+)\/([^\n"]+?)(?::(\d+))? "([^"\n]*)"/g, ([, project, path, line, name]) => ({ kind: 'code', project, path, line: line ? Number(line) : null, name })],
  [/\b(?!pensum|tabula|forma)[a-z]+:[^/\n"]+\/([0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}(?:\/[\w-]+)?)(?::(\d+))?/g, ([, id, line]) => (line ? { kind: 'call', agent: id, line: Number(line) } : { kind: 'agent', id })],
]
/** Every whole reference in a text, with where it stands up to its title. */
export function spans(text: string) {
  const found = forms.flatMap(([form, named]) => [...text.matchAll(form)].map((hit) => ({ from: hit.index, to: hit.index + hit[0].replace(/ "[^"\n]*"$/, '').length, named: named(hit) })))
  return found.sort((a, b) => a.from - b.from)
}
const bare = /\b[a-z]{1,8}-[a-z0-9]{4,6}\b|\b[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}(?:\/[\w-]+)?\b/g

/**
 * All things that a text names, each once, in their order. Whole references count first; without one, ids that stand
 * alone or within a sentence, as far as `known` knows what they are.
 */
export function read(text: string, known: (id: string) => 'task' | 'memory' | 'missing' | null): Named[] {
  const found: { at: number; named: Named }[] = []
  for (const { from, named: one } of spans(text)) {
    const is = one.kind === 'task' || one.kind === 'memory' ? known(one.id) : null
    found.push({ at: from, named: is === 'missing' && 'id' in one ? { kind: 'missing', id: one.id } : one })
  }
  if (!found.length)
    for (const hit of text.matchAll(bare)) {
      const kind = hit[0].length > 30 ? 'agent' : known(hit[0])
      if (kind) found.push({ at: hit.index, named: { kind, id: hit[0] } })
    }
  const seen = new Set<string>()
  const all = found.sort((a, b) => a.at - b.at).map(({ named }) => named)
  return all.filter((named) => !seen.has(JSON.stringify(named)) && seen.add(JSON.stringify(named)))
}
