<script lang="ts" module>
  /** What was typed or pasted last, for the next time the box is opened. */
  let last = { q: '', pasted: '' }
</script>

<script lang="ts">
  import Pin from './Pin.svelte'
  // One box over everything. Each kind answers by itself, so that a slow one holds up no other.
  import { untrack } from 'svelte'
  import { above, last as wordOf, plain } from '../lib/code.ts'
  import { data, get, stage, type Agent, type Call, type Item, type Memory } from '../lib/data.svelte.ts'
  import { route, split, to } from '../lib/route.svelte.ts'
  import { boxOf } from '../lib/move.ts'
  import { groupOf, named, wayTo } from '../lib/named.svelte.ts'
  import { lookUp, type Learned } from '../lib/spoken.ts'
  import { isReference, type Spoken } from '../lib/text.ts'
  import { app, when } from '../lib/words.ts'
  import { touch } from '../lib/phone.ts'
  import Chip from './Chip.svelte'
  import Middle from './Middle.svelte'
  import Icon from './Icon.svelte'

  let { close }: { close: () => void } = $props()
  type Row = { key: string; thing?: string; href?: string; id: string; title: string; project?: string | null; note?: string; state?: string }
  type Part = { name: string; rows: Row[]; wrong?: string; asked?: string }

  let q = $state(last.q)
  let at = $state(0)
  // What a pasted text names is listed, each thing once, in the order of the text.
  let pasted = $state(last.pasted)
  let parts = $state<Record<string, Part>>({})
  let dialog: HTMLDialogElement
  $effect(() => {
    dialog.showModal()
    // Typing takes its place.
    dialog.querySelector('input')!.select()
  })
  $effect(() => void (last = { q, pasted }))

  const line = (text: string | null) => (text ?? '').replace(/\s+/g, ' ')
  const kinds: Record<string, [string, (all: never[]) => Row[]]> = {
    tasks: ['Tasks', (all: Item[]) => all.map((i) => ({ key: i.id, thing: `task:${i.id}`, id: i.id, title: i.title, project: i.project, state: stage(i) }))],
    memories: ['Memories', (all: Memory[]) => all.map((m) => ({ key: m.id, thing: `memory:${m.id}`, id: m.id, title: line(m.text), ...(m.place === 'global' ? { note: m.place } : { project: m.place }) }))],
    agents: ['Agents', (all: Agent[]) => all.map((a) => ({ key: a.id, thing: `agent:${a.id}`, id: a.id.slice(0, 8), title: line(a.name ?? a.prompt), project: a.project, note: app(a.app), state: a.state }))],
    calls: ['Calls', (all: Call[]) => all.map((c) => ({ key: String(c.n), thing: `call:${c.n}`, id: `${c.tool}.${c.name}`, title: line(c.args), project: c.project, note: when(c.at) }))],
  }

  $effect(() => {
    const asked = q.trim()
    at = 0
    missing = false
    if (asked.length < 2 || isLong) return void (parts = {})
    const stop = new AbortController()
    const timer = setTimeout(() => {
      for (const [kind, [name, rows]] of Object.entries(kinds)) {
        parts[kind] = { name, rows: parts[kind]?.rows ?? [] }
        get<never[]>(`search/${kind}`, { q: asked }, stop.signal).then(
          (found) => (parts[kind] = { name, rows: rows(found), asked }),
          (e) => stop.signal.aborted || (parts[kind] = { name, rows: [], wrong: e.message, asked }),
        )
      }
    }, 160)
    return () => (clearTimeout(timer), stop.abort())
  })
  // What was copied in praetorium, or a sentence that names things, leads to them.
  const all = $derived(named(pasted || q))
  const names = $derived(all.filter((one) => one.kind !== 'missing'))
  const lost = $derived(all.flatMap((one) => (one.kind === 'missing' ? [one.id] : [])))
  async function goTo(all: ReturnType<typeof named>) {
    const thing = await wayTo(all)
    if (!thing) return void (missing = true)
    close()
    route.open(thing, null, false)
  }
  let missing = $state(false)
  function paste(event: ClipboardEvent) {
    const text = (event.clipboardData?.getData('text') ?? '').replaceAll('\r\n', '\n').trim()
    // The box has one line: it shows the text in one, and the text itself is read as it is.
    event.preventDefault()
    document.execCommand('insertText', false, line(text))
    if (line(text) === q) pasted = text
  }

  /** A whole text is only read for what it names; it is nothing to search for. */
  const isLong = $derived(!!pasted && (pasted.includes('\n') || pasted.length > 200))
  let spoken = $state.raw<Spoken[]>([])
  let learned = $state.raw<Learned>({ agents: new Map(), calls: new Map(), gone: new Map() })
  let failed = $state.raw<string[] | null>([])
  /** The rows as they stood when one began to go through them: what is found later comes after those. */
  let held = $state.raw<string[]>([])
  const hold = () => held.length || (held = told.map((row) => row.key))
  $effect(() => {
    const text = pasted
    spoken = []
    failed = text ? null : []
    held = []
    if (!text || !data.has.tasks || !data.has.memories) return
    const stop = new AbortController()
    untrack(() => lookUp(text, (all, more) => ((spoken = all), (learned = { ...more })), stop.signal)).then((why) => stop.signal.aborted || (failed = why))
    return () => stop.abort()
  })
  function rowOf(thing: string, word: string): Row {
    const [kind, id] = split(thing)
    const own = { key: thing, thing, id: word, title: id, note: '' }
    if (kind === 'task' && data.byId.has(id)) return kinds.tasks[1]([data.byId.get(id)!] as never[])[0]
    const gone = kind === 'memory' && learned.gone.get(id)
    if (gone) {
      const row = kinds.memories[1]([gone.memory] as never[])[0]
      if (gone.gone) row.note = gone.gone.split(' | ')[0]
      return row
    }
    if (kind === 'memory' && data.memoryById.has(id)) return kinds.memories[1]([data.memoryById.get(id)!] as never[])[0]
    const agent = kind === 'agent' && (data.liveById.get(id) ?? learned.agents.get(id))
    if (agent) return kinds.agents[1]([agent] as never[])[0]
    if (kind === 'call' && learned.calls.has(id)) return kinds.calls[1]([learned.calls.get(id)!] as never[])[0]
    if (thing.startsWith('file:')) return { ...own, thing: undefined, href: to('code', { path: id.replace(/:\d+$/, '') }), id: 'code', title: plain(id).slice(above(id.replace(/:\d+$/, ''), data.roots).length + 1) || id }
    if (kind === 'code') return { ...own, id: 'code', title: wordOf(id.split('#')[1].split(':')[0]), note: `${id.split('#')[0].split('/').at(-1)}${id.match(/:\d+$/)?.[0] ?? ''}` }
    return own
  }
  const told = $derived(
    spoken.filter(({ answer }) => !answer.lost).map(({ key, token, answer: { things } }): Row => {
      const row = things.length === 1 ? rowOf(things[0], token.text) : { key, thing: groupOf(things), id: token.text, title: `Open the ${things.length} things this names`, note: '' }
      return { ...row, key, id: token.what === 'commit' ? token.text : row.id }
    }).sort((a, b) => (held.indexOf(a.key) + 1 || Infinity) - (held.indexOf(b.key) + 1 || Infinity) || 0),
  )
  /** What opens all that is named: of a pasted text only when it is a copied group, or as long as its one thing is looked up. */
  const together = $derived.by((): Row | null => {
    const n = pasted && failed ? told.length : names.length
    if (pasted ? !(n > 1 && isReference(pasted)) && !(n === 1 && !told.length) : !n) return null
    return { key: 'named', id: n > 1 ? 'together' : 'id' in names[0] ? names[0].id.slice(0, 13) : names[0].kind, title: n > 1 ? `Open the ${n} things this names` : 'Open what this names', note: '' }
  })
  const missed = $derived(pasted ? spoken.flatMap(({ token, answer }) => (answer.lost ? [token.text] : [])) : lost)

  // What the text names stands above already.
  const listed = $derived(new Set(pasted ? told.map((row) => row.thing) : []))
  const shown = $derived(Object.keys(kinds).map((kind) => parts[kind]).filter(Boolean).map((part) => ({ ...part, rows: part.rows.filter((row) => !listed.has(row.thing)) })))
  const rows = $derived([
    ...(together ? [together] : []),
    ...(pasted ? told : []),
    ...shown.flatMap((part) => part.rows),
    ...(q.trim().length > 1 && !isLong ? [{ key: 'code', href: to('code', { pattern: q.trim() }), id: 'code', title: `Search the code for "${q.trim()}"`, note: '' }] : []),
  ])
  // Keep the names on the rows until both the paste and the search have answered for this text.
  const project = $derived.by(() => {
    if (failed === null || (!isLong && (!shown.length || shown.some((part) => part.asked !== q.trim())))) return
    const name = rows.find((row) => row.project && row.note === undefined)?.project
    return rows.every((row) => !row.project || row.project === name) ? name : undefined
  })
  function open(row: Row, from: Element | null) {
    if (row.key === 'named') return void goTo(names)
    const box = from && boxOf(from)
    close()
    if (row.thing) route.open(row.thing, box, false)
    else route.go(row.href!)
  }
  function key(event: KeyboardEvent) {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      hold()
      at = (at + (event.key === 'ArrowDown' ? 1 : -1) + rows.length) % Math.max(1, rows.length)
      queueMicrotask(() => dialog.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' }))
    } else if (event.key === 'Enter' && rows[at]) open(rows[at], dialog.querySelector('[aria-selected="true"]'))
  }
</script>

{#snippet found(row: Row)}
  <button class="row" role="option" aria-selected={rows[at]?.key === row.key} onclick={(event) => open(row, event.currentTarget)} tabindex="-1">
    <span class="id shrink"><Middle text={row.id} /></span><span class="lines title">{row.title}</span>
    {#if row.state}<Chip state={row.state} />{/if}
    {#if row.note !== undefined || !project}<span class="quiet small">{row.note ?? row.project}</span>{/if}
  </button>
{/snippet}

<dialog bind:this={dialog} onclose={close} onclick={(event) => event.target === dialog && close()} onpointermove={(event) => (event.target as Element).closest('.scroll') && hold()} aria-label="Search">
  <div class="card box">
    <div class="ask"><Icon name="search" /><input bind:value={q} oninput={() => (pasted = '')} onkeydown={key} onpaste={paste} placeholder="Search tasks, memories, agents and calls" aria-label="Search tasks, memories, agents and calls" />{#if q.trim().length >= 2 && !isLong}<Pin source={'search:' + q.trim()} />{/if}</div>
    {#if project}<h2 class="small lines">{project}</h2>{/if}
    <div class="scroll" role="listbox" aria-label="Found">
      {#if together}{@render found(together)}{/if}
      {#if pasted}{#each told as row (row.key)}{@render found(row)}{/each}{/if}
      {#if missed.length}<p class="small wrong" role="alert">Not known here: {missed.join(', ')}</p>{/if}
      {#each failed as why (why)}<p class="quiet small wrong">{why}</p>{/each}
      {#if missing}<p class="quiet small wrong" role="alert">This names something that is not known on this machine.</p>{/if}
      {#each shown as part (part.name)}
        {#if part.rows.length || part.wrong}
          <h2>{part.name}</h2>
          {#if part.wrong}<p class="quiet small wrong">{part.wrong}</p>{/if}
          {#each part.rows as row (row.key)}{@render found(row)}{/each}
        {/if}
      {:else}
        {#if !pasted}<p class="tell">Tasks and memories are found by what they mean as well as by their words. Paste a copied reference, an id or a text from a chat, and all that it names is listed.{touch ? '' : ' Arrow keys choose, Enter opens. Outside this box the keys 1 to 9 change the view, j and k go through a list, and c copies a reference to what is chosen; Ctrl and Shift with a click choose several.'}</p>{/if}
      {/each}
      {#if rows.at(-1)?.key === 'code'}{@render found(rows.at(-1)!)}{/if}
    </div>
  </div>
</dialog>

<style>
  dialog {
    width: min(820px, 94vw);
    max-height: 78vh;
    margin: 9vh auto 0;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
  }
  dialog::backdrop {
    background: color-mix(in srgb, var(--ground) 72%, transparent);
  }
  .box {
    display: flex;
    flex-direction: column;
    max-height: 78vh;
    padding: 12px;
    border-color: var(--line-strong);
  }
  .ask {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 12px 12px;
    color: var(--ink-3);
  }
  input {
    flex: 1;
    border: 0;
    outline: 0;
    background: none;
    color: var(--ink);
    font-size: 16px;
    font-weight: 300;
  }
  h2 {
    flex: none;
    padding: 12px 12px 4px;
    color: var(--ink-3);
    font-size: 12.5px;
  }
  .tell {
    padding: 12px 12px 16px;
    color: var(--ink-2);
  }
  .wrong {
    padding: 2px 12px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 34px;
    padding: 4px 12px;
    border-radius: var(--radius-in);
  }
  .row .id {
    flex: 0 0 112px;
  }
  .title {
    flex: 1;
  }
  .row[aria-selected='true'],
  .row:hover {
    background: var(--raised);
  }
</style>
