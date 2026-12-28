<script lang="ts">
  import type { Agent } from '../lib/data.svelte.ts'
  import { to } from '../lib/route.svelte.ts'
  import { account, lasting, model, when } from '../lib/words.ts'
  import Chip from './Chip.svelte'
  let { agent, depth = 0, on = false, now }: { agent: Agent; depth?: number; on?: boolean; now: number } = $props()
  const line = (text: string | null) => (text ?? '').replace(/\s+/g, ' ')
  const said = $derived(line(agent.latest ?? agent.prompt))
</script>

<a class="row" href={to('agents', agent.id)} aria-current={on || undefined} style:--d={depth} data-row>
  <span title={agent.why}><Chip state={agent.state} /></span>
  <span class="who">
    <span class="cut name">{agent.name ?? agent.role ?? (line(agent.prompt).slice(0, 80) || agent.id.slice(0, 8))}</span>
    <span class="cut small quiet">{said || 'no prompt recorded'}</span>
  </span>
  <span class="made">
    <span class="cut">{model(agent.model)}</span>
    <span class="cut small quiet">{account(agent.app, agent.account)}</span>
  </span>
  <span class="made">
    <span class="cut">{agent.project ?? 'no project'}</span>
    <span class="cut small quiet">{agent.calls} calls{agent.children ? `, started ${agent.children}` : ''}</span>
  </span>
  <span class="time small quiet">
    {agent.state === 'ended' ? when(agent.updated, now) : agent.started ? `for ${lasting(now - agent.started)}` : ''}
  </span>
</a>

<style>
  .row {
    display: grid;
    grid-template-columns: 88px minmax(0, 1fr) 190px 150px 96px;
    align-items: center;
    gap: 14px;
    height: 50px;
    padding: 0 14px 0 calc(12px + var(--d) * 26px);
    border-radius: 12px;
    content-visibility: auto;
    contain-intrinsic-height: 50px;
  }
  .row:hover {
    background: var(--raised);
  }
  .row[aria-current] {
    background: color-mix(in srgb, var(--wool) 22%, transparent);
  }
  .who,
  .made {
    display: grid;
    min-width: 0;
    line-height: 1.32;
  }
  .name {
    font-weight: 500;
  }
  .time {
    text-align: right;
  }
  @media (max-width: 1250px) {
    .row {
      grid-template-columns: 88px minmax(0, 1fr) 160px 96px;
    }
    .made:nth-of-type(4) {
      display: none;
    }
  }
</style>
