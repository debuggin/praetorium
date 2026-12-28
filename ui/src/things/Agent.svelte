<script lang="ts">
  import { data, holderOf, type Agent, type Call } from '../lib/data.svelte.ts'
  import { into, to } from '../lib/route.svelte.ts'
  import { thing } from '../lib/things.svelte.ts'
  import { account, lasting, many, model, whole as time } from '../lib/words.ts'
  import CallRow from '../parts/CallRow.svelte'
  import Glyph from '../parts/Glyph.svelte'
  import Head from '../parts/Head.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Rich from '../parts/Rich.svelte'
  import TaskRow from '../parts/TaskRow.svelte'

  type Whole = { agent: Agent; parent: Agent | null; children: Agent[]; file: string | null }
  let { id }: { id: string } = $props()
  const whole = thing<Whole>(() => 'agent', () => ({ id }), () => data.agents)
  const calls = thing<{ calls: Call[]; total: number }>(() => 'calls', () => ({ agent: id }), () => data.calls)
  const agent = $derived(whole.is?.agent ?? data.liveById.get(id))
  const has = $derived(data.tasks.filter((item) => item.state === 'claimed' && holderOf(item) === id))
  const title = (one: Agent) => one.name ?? one.role ?? one.prompt?.slice(0, 80) ?? one.id
  $effect(() => {
    if (agent) data.name(id, title(agent))
  })
</script>

{#snippet other(one: Agent)}
  <a class="row who" {...into(`agent:${one.id}`)}><Glyph state={one.state} /><span class="cut">{title(one)}</span><span class="small quiet push">{model(one.model)}</span></a>
{/snippet}

{#if whole.wrong}
  <Nothing kind="failed" says={whole.wrong} />
{:else if agent}
  <Head state={agent.state} id={id.slice(0, 8)} title={title(agent)}
    ways={[{ name: many(agent.calls, 'call'), href: to('history', { agent: id }) }, { name: 'Its objects', href: to('objects', { from: `agent:${id}` }) }]}>
    {#snippet facts()}{model(agent.model)}, {account(agent.app, agent.account)}{agent.project ? `, in ${agent.project}` : ''}<br /><span class="quiet">{agent.why}</span>{/snippet}
  </Head>
  {#if has.length}<h2>Has claimed</h2><div class="rows">{#each has as item (item.id)}<TaskRow {item} />{/each}</div>{/if}
  {#if agent.latest && agent.latest !== agent.prompt}<h2>Asked last</h2><p class="said"><Rich text={agent.latest} /></p>{/if}
  <h2>{!agent.latest || agent.latest === agent.prompt ? 'Its prompt' : 'Asked first'}</h2>
  <p class="said"><Rich text={agent.prompt ?? 'No prompt was recorded.'} /></p>
  {#if calls.is?.calls.length}
    <h2>Its last calls to the tools</h2>
    <div class="rows">{#each calls.is.calls.slice(0, 8) as call (call.n)}<CallRow {call} by={false} />{/each}</div>
    {#if calls.is.total > 8}<p class="more"><a class="pill tight" href={to('history', { agent: id })}>All {many(calls.is.total, 'call')}</a></p>{/if}
  {/if}
  {#if whole.is?.parent}<h2>Started by</h2><div class="rows">{@render other(whole.is.parent)}</div>{/if}
  {#if whole.is?.children.length}<h2>Started {many(whole.is.children.length, 'agent')}</h2><div class="rows">{#each whole.is.children as child (child.id)}{@render other(child)}{/each}</div>{/if}
  <h2>Where and when</h2>
  <dl>
    <dt>Folder</dt><dd class="code">{agent.cwd ?? 'unknown'}</dd>
    <dt>Began</dt><dd>{agent.started ? time(agent.started) : 'unknown'}</dd>
    <dt>Last wrote</dt><dd>{agent.updated ? time(agent.updated) : 'unknown'}{agent.started && agent.updated ? `, ${lasting(agent.updated - agent.started)} after it began` : ''}</dd>
    {#if agent.role}<dt>Kind</dt><dd>{agent.role}</dd>{/if}
    <dt>Id</dt><dd class="code">{id}</dd>
    {#if whole.is?.file}<dt>Written in</dt><dd class="code">{whole.is.file}</dd>{/if}
  </dl>
{:else}
  <Nothing kind="loading" says="Looking it up" />
{/if}

<style>
  .said {
    max-height: 300px;
    overflow: auto;
  }
  .more {
    margin-top: 8px;
  }
  dl {
    display: grid;
    grid-template-columns: 84px minmax(0, 1fr);
    gap: 5px 12px;
    margin: 0;
  }
  dt {
    color: var(--ink-3);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
</style>
