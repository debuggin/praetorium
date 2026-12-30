<script lang="ts">
  // An agent on one row: who it is and what is assigned to it, the step it is in and since when, and how long it is idle.
  // These are facts with their times: whether that is long, one sees by the step.
  import { data, titleOf, type Agent } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import { lasting, line, many, modelOf, step, when } from '../lib/words.ts'
  import Account from './Account.svelte'
  import Glyph from './Glyph.svelte'
  import Hold from './Hold.svelte'
  import Mark from './Mark.svelte'
  let { agent, depth = 0, now }: { agent: Agent; depth?: number; now: number } = $props()
  const has = $derived(data.claimedBy.get(agent.id) ?? [])
  const live = $derived(agent.state !== 'ended')
  const doing = $derived(agent.doing.at(-1))
  const about = $derived(line(agent.latest ?? agent.prompt) || 'No prompt was recorded')
</script>

<Hold thing="agent:{agent.id}" line={() => write.agent(agent)}>
  <a class="row agent" {...into(`agent:${agent.id}`)} style:--d={depth}>
    <Glyph state={agent.state} tone={data.toneOf(agent.id)} />
    <span class="two">
      <span class="lines name">{titleOf(agent)}</span>
      {#if has.length}
        <span class="lines small" data-tip={has.map((item) => `${item.id} ${item.title}`).join('\n')}>
          <span class="id">{has[0].id}</span> {has[0].title}{#if has.length === 2}, <span class="id">{has[1].id}</span> {has[1].title}{:else if has.length > 2}, and {has.length - 1} more{/if}
        </span>
      {:else}<span class="lines small quiet">{agent.state === 'running' && data.has.tasks && !data.tasksAway ? 'Nothing assigned. ' : ''}{about}</span>{/if}
    </span>
    <span class="two doing">
      {#if doing}
        <span class="lines" data-tip={doing.text}><b>{doing.tool}</b> <span class="code">{step(doing)}</span></span>
        <span class="lines small quiet">For {lasting(now - doing.at)}{agent.doing.length > 1 ? `, with ${agent.doing.length - 1} more at once` : ''}{doing.note ? `: ${doing.note}` : ''}</span>
      {:else}
        <span class="lines small quiet">{agent.state === 'running' ? 'Between two steps: the model is thinking, or it waits for a message' : agent.why}</span>
      {/if}
    </span>
    <span class="two home">
      <span class="cut">{modelOf(agent)}</span>
      <span class="small app"><Mark name={agent.app} size={13} /><Account of={agent.app} account={agent.account} /></span>
    </span>
    <span class="two last">
      <span class="cut" data-tip="Its last sign: {when(agent.updated, now)}">{!live ? when(agent.updated, now) : agent.updated ? `Idle ${lasting(now - agent.updated)}` : 'No sign yet'}</span>
      <span class="cut small quiet">{live && agent.started ? `Began ${lasting(now - agent.started)} ago` : `${many(agent.calls, 'call')}${agent.children ? `, started ${agent.children}` : ''}`}</span>
    </span>
  </a>
</Hold>

<style>
  .agent {
    display: grid;
    grid-template-columns: 12px minmax(0, 1fr) minmax(0, 1fr) minmax(0, 190px) 146px;
    align-items: center;
    gap: 14px;
    min-height: 50px;
    margin-left: calc(var(--d) * 28px);
    padding: 0 14px;
    border-radius: 10px;
    content-visibility: auto;
    contain-intrinsic-height: auto 50px;
  }
  .two {
    display: grid;
    min-width: 0;
    line-height: 1.4;
  }
  .name {
    font-weight: 500;
  }
  b {
    font-weight: 500;
  }
  .doing .code {
    color: var(--ink-2);
  }
  .app {
    color: var(--ink-2);
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .last {
    text-align: right;
  }
  /* Beside a panel or in a narrow window the row keeps who, what and how long. */
  @container list (max-width: 860px) {
    .agent {
      grid-template-columns: 12px minmax(0, 1fr) minmax(0, 1fr) 128px;
    }
    .home {
      display: none;
    }
  }
  @container list (max-width: 560px) {
    .agent {
      grid-template-columns: 12px minmax(0, 1fr) 112px;
    }
    .doing {
      display: none;
    }
  }
</style>
