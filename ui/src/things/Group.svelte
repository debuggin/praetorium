<script lang="ts">
  // Several things at once, as they were named together.
  import { last } from '../lib/code.ts'
  import { data, get, type Call } from '../lib/data.svelte.ts'
  import { lineFor, thingsIn } from '../lib/named.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { together } from '../lib/picks.svelte.ts'
  import { into, split } from '../lib/route.svelte.ts'
  import { many } from '../lib/words.ts'
  import AgentLink from '../parts/AgentLink.svelte'
  import CallRow from '../parts/CallRow.svelte'
  import Head from '../parts/Head.svelte'
  import Hold from '../parts/Hold.svelte'
  import Middle from '../parts/Middle.svelte'
  import MemoryLink from '../parts/MemoryLink.svelte'
  import TaskRow from '../parts/TaskRow.svelte'
  let { id }: { id: string } = $props()
  const things = $derived(thingsIn(id))
  const parts = $derived([...Map.groupBy(things.map(split), ([kind]) => kind)])
  const names: Record<string, [string, string?]> = { task: ['item'], memory: ['memory', 'memories'], agent: ['agent'], call: ['call'], code: ['place in code', 'places in code'], project: ['project'] }
  let calls = $state.raw<Record<string, Call>>({})
  $effect(() => {
    for (const [kind, n] of things.map(split)) if (kind === 'call' && !calls[n]) get<Call>(`call/${n}`).then((call) => (calls = { ...calls, [n]: call }), () => {})
  })
</script>

<Head line={() => together(things.map((thing) => lineFor(thing, { agents: new Map(), calls: new Map(Object.entries(calls)) })))} id="Together" title={many(things.length, 'thing')} />
{#each parts as [kind, all] (kind)}
  <h2>{many(all.length, ...(names[kind] ?? [kind]))}</h2>
  <div class="rows">
    {#each all as [, id] (id)}
      {#if kind === 'task' && data.byId.has(id)}<TaskRow item={data.byId.get(id)!} />
      {:else if kind === 'memory'}<MemoryLink {id} />
      {:else if kind === 'agent'}<AgentLink {id} />
      {:else if kind === 'call' && calls[id]}<CallRow call={calls[id]} />
      {:else if kind === 'code'}<a class="row who" {...into(`code:${id}`)}><span class="code cut">{last(id.split('#')[1] ?? id)}</span><span class="small quiet push shrink"><Middle text={id.split('#')[0]} /></span></a>
      {:else if kind === 'project'}<Hold thing="project:{id}" line={() => write.project(id)}><a class="row who" {...into(`project:${id}`)}>{id}</a></Hold>
      {:else}<p class="row who"><span class="code cut">{id}</span><span class="small quiet push">Not known here</span></p>{/if}
    {/each}
  </div>
{/each}
