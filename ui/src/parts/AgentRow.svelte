<script lang="ts">
  // An agent on one row: who it is and what it has claimed, the step it is in and since when, and how long it is silent.
  // These are facts with their times: whether a silence is long, one sees by the step.
  import { data, titleOf, type Agent } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import { account, app, lasting, line, many, model, step, when } from '../lib/words.ts'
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
    <Glyph state={agent.state} />
    <span class="two">
      <span class="lines name">{titleOf(agent)}</span>
      {#if has.length}
        <span class="lines small" data-tip={has.length < 2 ? undefined : has.map((item) => `${item.id} ${item.title}`).join('\n')}><span class="id">{has[0].id}</span> {has[0].title === titleOf(agent) ? 'is what it has claimed' : has[0].title}{has.length > 1 ? `, and ${has.length - 1} more` : ''}</span>
      {:else}<span class="lines small quiet">{agent.state === 'running' && data.has.tasks && !data.tasksAway ? 'Nothing claimed. ' : ''}{about}</span>{/if}
    </span>
    <span class="two doing">
      {#if doing}
        <!-- What the agent itself says of the step reads better than the command. -->
        <span class="lines" data-tip={doing.text}><b>{doing.tool}</b> {#if doing.note}{doing.note}{:else}<span class="code">{step(doing)}</span>{/if}</span>
        <span class="small quiet">for {lasting(now - doing.at)}{agent.doing.length > 1 ? `, with ${agent.doing.length - 1} more at once` : ''}</span>
      {:else}
        <span class="lines small quiet" data-tip={agent.state === 'running' ? 'The model is thinking, or it waits for a message' : undefined}>{agent.state === 'running' ? 'Between two steps' : agent.why}</span>
      {/if}
    </span>
    <span class="two home">
      <span class="cut">{model(agent.model)}</span>
      <span class="small quiet app" data-tip={account(agent.app, agent.account)}><Mark name={agent.app} size={13} /><span class="cut">{agent.account === agent.app ? app(agent.app) : agent.account}</span></span>
    </span>
    <span class="two last">
      <span class="cut" data-tip="Its last sign: {when(agent.updated, now)}">{!live ? when(agent.updated, now) : agent.updated ? `${agent.state === 'idle' ? 'idle' : 'silent'} ${lasting(now - agent.updated)}` : 'no sign yet'}</span>
      <span class="cut small quiet">{live && agent.started ? `began ${lasting(now - agent.started)} ago` : `${many(agent.calls, 'call')}${agent.children ? `, started ${agent.children}` : ''}`}</span>
    </span>
  </a>
</Hold>

<style>
  .agent {
    display: grid;
    grid-template-columns: 12px minmax(0, 1.2fr) minmax(0, 1fr) 160px 124px;
    align-items: center;
    gap: 16px;
    min-height: 50px;
    margin-left: calc(var(--d) * 28px);
    padding: 6px 16px;
    border-radius: var(--radius-in);
    content-visibility: auto;
    contain-intrinsic-height: auto 50px;
  }
  .two {
    display: grid;
    min-width: 0;
    line-height: 1.4;
  }
  .small {
    --n: 3;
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
