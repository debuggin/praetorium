<script lang="ts">
  import { data, titleOf, type Agent, type Call } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { to } from '../lib/route.svelte.ts'
  import { thing } from '../lib/things.svelte.ts'
  import { lasting, many, modelOf, whole as time } from '../lib/words.ts'
  import CallRow from '../parts/CallRow.svelte'
  import Account from '../parts/Account.svelte'
  import AgentLink from '../parts/AgentLink.svelte'
  import Copy from '../parts/Copy.svelte'
  import Head from '../parts/Head.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Rich from '../parts/Rich.svelte'
  import TaskRow from '../parts/TaskRow.svelte'

  type Whole = { agent: Agent; parent: Agent | null; children: Agent[] }
  let { id }: { id: string } = $props()
  const whole = thing<Whole>(() => 'agent', () => ({ id }), () => data.agents)
  const calls = thing<{ calls: Call[]; total: number }>(() => 'calls', () => ({ agent: id }), () => data.calls)
  const agent = $derived(whole.is?.agent ?? data.liveById.get(id))
  const has = $derived(data.claimedBy.get(id) ?? [])
  let now = $state(Date.now())
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 10_000)
    return () => clearInterval(timer)
  })
  $effect(() => {
    if (agent) data.name(id, titleOf(agent))
  })
</script>

{#if whole.wrong}
  <Nothing kind="failed" says={whole.wrong} />
{:else if agent}
  <Head state={agent.state} id={id.slice(0, 8)} title={titleOf(agent)} line={() => write.agent(agent)}
    ways={[{ name: many(agent.calls, 'call'), href: to('history', { agent: id }) }, { name: 'Its objects', href: to('objects', { from: `agent:${id}` }) }]}>
    {#snippet facts()}{modelOf(agent)}, <Account of={agent.app} account={agent.account} />{agent.project ? `, in ${agent.project}` : ''}<br /><span class="quiet">{agent.why}</span>{/snippet}
  </Head>
  {#if agent.state !== 'ended'}
    <h2>Now</h2>
    {#each agent.doing as doing (doing.id)}
      <div class="said"><p class="small quiet">{doing.tool}, for {lasting(now - doing.at)}{doing.note ? `: ${doing.note}` : ''}</p><p class="code">{doing.text}</p></div>
    {:else}<p>{agent.state === 'running' ? 'It is between two steps: the model is thinking, or it waits for a message.' : agent.why}</p>{/each}
    <p class="small quiet sign">Its last sign was {agent.updated ? `${lasting(now - agent.updated)} ago` : 'never seen'}{agent.started ? `, it began ${lasting(now - agent.started)} ago` : ''}.</p>
  {/if}
  {#if has.length}<h2>Assigned to it</h2><div class="rows">{#each has as item (item.id)}<TaskRow {item} />{/each}</div>{/if}
  {#if agent.latest && agent.latest !== agent.prompt}<h2>Asked last</h2><p class="said"><Rich text={agent.latest} /></p>{/if}
  <h2>{!agent.latest || agent.latest === agent.prompt ? 'Its prompt' : 'Asked first'}</h2>
  <p class="said"><Rich text={agent.prompt ?? 'No prompt was recorded.'} /></p>
  {#if calls.is?.calls.length}
    <h2>Its last calls to the tools</h2>
    <div class="rows">{#each calls.is.calls.slice(0, 8) as call (call.n)}<CallRow {call} by={false} />{/each}</div>
    {#if calls.is.total > 8}<p class="more"><a class="pill tight" href={to('history', { agent: id })}>All {many(calls.is.total, 'call')}</a></p>{/if}
  {/if}
  {#if whole.is?.parent}<h2>Started by</h2><div class="rows"><AgentLink id={whole.is.parent.id} agent={whole.is.parent} /></div>{/if}
  {#if whole.is?.children.length}<h2 class="copies">Started {many(whole.is.children.length, 'agent')}<Copy all={() => whole.is!.children.map(write.agent)} n={whole.is.children.length} says="agents started by {id}" /></h2><div class="rows">{#each whole.is.children as child (child.id)}<AgentLink id={child.id} agent={child} />{/each}</div>{/if}
  <h2>Where and when</h2>
  <dl>
    <dt>Folder</dt><dd class="code">{agent.cwd ?? 'Unknown'}</dd>
    <dt>Began</dt><dd>{agent.started ? time(agent.started) : 'Unknown'}</dd>
    <dt>Last wrote</dt><dd>{agent.updated ? time(agent.updated) : 'Unknown'}{agent.started && agent.updated ? `, ${lasting(agent.updated - agent.started)} after it began` : ''}</dd>
    {#if agent.role}<dt>Kind</dt><dd>{agent.role}</dd>{/if}
    <dt>Id</dt><dd class="code">{id}</dd>
    {#if agent.file}<dt>Written in</dt><dd class="code">{agent.file}</dd>{/if}
  </dl>
{:else}
  <Nothing kind="loading" says="Looking it up" />
{/if}

<style>
  .said {
    max-height: 300px;
    overflow: auto;
  }
  .said p {
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
  .sign {
    margin-top: 6px;
  }
  .more {
    margin-top: 8px;
  }
  dl {
    display: grid;
    grid-template-columns: 84px minmax(0, 1fr);
    gap: 4px 12px;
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
