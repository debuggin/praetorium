<script lang="ts">
  import type { Agent } from '../lib/data.svelte.ts'
  import { into } from '../lib/route.svelte.ts'
  import { account, lasting, many, model, when } from '../lib/words.ts'
  import Glyph from './Glyph.svelte'
  import Mark from './Mark.svelte'
  let { agent, depth = 0, now }: { agent: Agent; depth?: number; now: number } = $props()
  const line = (text: string | null) => (text ?? '').replace(/\s+/g, ' ')
</script>

<a class="row agent" {...into(`agent:${agent.id}`)} data-move="agent:{agent.id}" style:--d={depth} title={agent.why}>
  <Glyph state={agent.state} />
  <span class="two">
    <span class="cut name">{agent.name ?? agent.role ?? (line(agent.prompt).slice(0, 80) || agent.id.slice(0, 8))}</span>
    <span class="cut small quiet">{line(agent.latest ?? agent.prompt) || 'No prompt was recorded'}</span>
  </span>
  <span class="two">
    <span class="cut">{model(agent.model)}</span>
    <span class="small quiet home"><Mark name={agent.app} size={13} /><span class="cut">{account(agent.app, agent.account)}</span></span>
  </span>
  <span class="two last">
    <span class="cut">{agent.state === 'ended' ? when(agent.updated, now) : agent.started ? lasting(now - agent.started) : ''}</span>
    <span class="cut small quiet">{many(agent.calls, 'call')}{agent.children ? `, started ${agent.children}` : ''}</span>
  </span>
</a>

<style>
  .agent {
    position: relative;
    display: grid;
    grid-template-columns: 12px minmax(0, 1fr) 190px 142px;
    align-items: center;
    gap: 14px;
    height: 50px;
    margin-left: calc(var(--d) * 28px);
    padding: 0 14px;
    border-radius: 10px;
    content-visibility: auto;
    contain-intrinsic-height: 50px;
  }
  .two {
    display: grid;
    min-width: 0;
    line-height: 1.35;
  }
  .name {
    font-weight: 500;
  }
  .home {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .last {
    text-align: right;
  }
</style>
