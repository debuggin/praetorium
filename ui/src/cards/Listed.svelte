<script lang="ts">
  import { clock } from '../lib/clock.svelte.ts'
  import { data, type Agent, type Call, type Item, type Memory } from '../lib/data.svelte.ts'
  import { agentsMatching, tasksMatching, timed } from '../lib/filters.ts'
  import { pinOf } from '../lib/pins.ts'
  import { todays } from '../lib/progress.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import { steady } from '../lib/steady.svelte.ts'
  import { thing } from '../lib/things.svelte.ts'
  import { count } from '../lib/words.ts'
  import AgentRow from '../parts/AgentRow.svelte'
  import CallRow from '../parts/CallRow.svelte'
  import Hold from '../parts/Hold.svelte'
  import TaskRow from '../parts/TaskRow.svelte'
  import Card from './Card.svelte'

  let { source }: { source: string } = $props()
  const pin = $derived(pinOf(source))
  const f = $derived(pin.filter)
  const hidden = $derived(new Set((f.hide === 'none' ? '' : f.hide ?? '').split(',').filter(Boolean)))
  const limit = 40
  /** A span up to now goes on with each call that comes. */
  const at = $derived((void data.calls, timed(f)))
  const calls = thing<{ calls: Call[]; total: number }>(() => pin.kind === 'list' && pin.view === 'history' ? 'calls' : '', () => ({ ...at, limit }), () => data.calls)
  const agents = thing<{ ended: Agent[]; total: number }>(() => pin.kind === 'list' && pin.view === 'agents' && !hidden.has('ended') ? 'agents' : '', () => ({ ...f, limit }), () => data.ends)
  const memories = thing<Memory[]>(() => pin.kind === 'list' && pin.view === 'memories' && f.q?.trim() ? 'memories/find' : '',
    () => ({ q: f.q.trim(), exact: f.exact === 'yes', project: f.place === 'global' ? '' : f.place }), () => data.memories)
  const agent = thing<{ agent: Agent }>(() => pin.kind === 'agent' && !data.liveById.has(pin.value) ? 'agent' : '', () => ({ id: pin.value }), () => data.ends)

  function search<T>(kind: string, again: () => unknown) {
    return thing<T[]>(() => pin.kind === 'search' ? 'search/' + kind : '', () => ({ q: pin.value }), again)
  }
  const foundTasks = search<Item>('tasks', () => data.tasks)
  const foundMemories = search<Memory>('memories', () => data.memories)
  const foundAgents = search<Agent>('agents', () => data.agents)
  const foundCalls = search<Call>('calls', () => data.calls)
  const wrong = $derived(calls.wrong || agents.wrong || memories.wrong || agent.wrong ||
    foundTasks.wrong || foundMemories.wrong || foundAgents.wrong || foundCalls.wrong)

  type Row = Item | Memory | Agent | Call
  const first = (rows: Row[], total = rows.length) => ({ rows: rows.slice(0, limit), total })
  const results = $derived.by(() => {
    if (pin.kind === 'search') {
      if (!foundTasks.is || !foundMemories.is || !foundAgents.is || !foundCalls.is) return
      return first([...foundTasks.is, ...foundMemories.is, ...foundAgents.is, ...foundCalls.is])
    }
    if (pin.kind === 'agent') {
      const one = data.liveById.get(pin.value) ?? agent.is?.agent
      return one && first([one])
    }
    if (pin.kind === 'memory') {
      const one = data.memoryById.get(pin.value)
      return data.has.memories ? first(one ? [one] : []) : undefined
    }
    if (pin.view === 'tasks') {
      const fits = tasksMatching(f, hidden)
      const all = (f.today ? todays(data.tasks, f.today, clock.now) : data.tasks)
        .filter((item) => (!f.project || f.project === 'all' || f.project === item.project) && fits(item))
      return first(f.today ? all : all.sort((a,b) => (a.priority ?? 9) - (b.priority ?? 9)))
    }
    if (pin.view === 'agents') {
      const fits = agentsMatching(f)
      const live = data.live.filter((a) => fits(a) && !hidden.has(a.state))
      const ended = (agents.is?.ended ?? []).filter((a) => !data.liveById.has(a.id))
      return first([...live, ...ended], live.length + (agents.is?.total ?? 0))
    }
    if (pin.view === 'memories') {
      const all = f.q?.trim() ? memories.is : data.memories
      return all ? first(all.filter((m) => !f.place || f.place === m.place)) : undefined
    }
    if (pin.view === 'history' && calls.is) return first(calls.is.calls, calls.is.total)
  })
  const key = (row: Row) => 'n' in row ? 'call:' + row.n : ('app' in row ? 'agent:' : 'kind' in row ? 'task:' : 'memory:') + row.id
  const list = steady(() => results?.rows ?? [], key)
  const link = $derived(pin.kind === 'list' ? { href: '#/' + pin.value, name: results ? 'All ' + count(results.total) : 'Open' } : undefined)
</script>

<Card title={pin.title} {list} {link} needs={pin.view === 'tasks' ? 'tasks' : undefined}>
  {#if pin.detail && (link || pin.kind === 'search')}<p class="quiet small lines">{pin.detail}</p>{/if}
  {#if wrong}<p role="alert">{wrong}</p>{/if}
  {#each list.all as row (key(row))}
    {#if 'n' in row}<CallRow call={row} />
    {:else if 'app' in row}
      <AgentRow agent={row} now={clock.now} />
      {#if pin.kind === 'agent' && row.last_line}<p class="reply">{row.last_line}</p>{/if}
    {:else if 'kind' in row}<TaskRow item={row} bare />
    {:else}
      <Hold thing={key(row)} line={() => write.memory(row)}>
        <a class="row" {...into(key(row))}><span class="lines">{row.text}</span></a>
      </Hold>
    {/if}
  {:else}
    {#if !wrong}
    <p class="quiet">{results ? 'Nothing found.' : 'Looking up ' + pin.title.toLowerCase()}</p>{/if}
  {/each}
</Card>

<style>
  .row { display: flex; align-items: center; padding: 8px 10px; --n: 4 }
  .reply { margin-top: 12px; white-space: pre-wrap }
</style>
