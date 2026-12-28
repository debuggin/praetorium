<script lang="ts">
  import { replies, waiting } from '../lib/board.ts'
  import { clock } from '../lib/clock.svelte.ts'
  import { data, titleOf } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import { steady } from '../lib/steady.svelte.ts'
  import { lasting } from '../lib/words.ts'
  import Glyph from '../parts/Glyph.svelte'
  import Hold from '../parts/Hold.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Card from './Card.svelte'

  const pending = $derived(waiting(data.live, data.claimedBy, data.after))
  const ended = $derived(replies(data.live))
  const list = steady(() => [...pending, ...ended.map((agent) => ({ agent, ask: null, blocked: [] }))], ({ agent }) => agent.id)
  const present = $derived(new Set([...pending.map(({ agent }) => agent), ...ended]))
</script>

<Card title="Waiting for you" {list}>
  {#each list.all.filter(({ agent }) => present.has(agent)).toSorted((a, b) => Number(!!b.ask) - Number(!!a.ask)) as { agent, ask, blocked } (agent.id)}
    <!-- While the pointer holds the order, an answered question must still go away. -->
    {#if ask}
      <Hold thing="agent:{agent.id}" line={() => write.agent(agent)}>
        <a class="row question" {...into(`agent:${agent.id}`)}>
          <span class="by"><Glyph state="running" size={18} />{titleOf(agent)}{ask.at ? ` · ${lasting(clock.now - ask.at)} ago` : ''}</span>
          {#each ask.questions ?? [] as words}<span class="words">{words}</span>{/each}
        </a>
      </Hold>
      {#each blocked as item (item.id)}
        <Hold thing="task:{item.id}" line={() => write.task(item)}>
          <a class="row blocked" {...into(`task:${item.id}`)}><Glyph state="waiting" size={16} /><span>On hold · {item.title}</span></a>
        </Hold>
      {/each}
    {:else}
      <Hold thing="agent:{agent.id}" line={() => write.agent(agent)}>
        <a class="row reply" {...into(`agent:${agent.id}`)}>
          <span class="cut">{titleOf(agent)}</span>
          <span class="quiet">Ended its turn{agent.turned ? ` · ${lasting(clock.now - agent.turned)} ago` : ''}</span>
          <span>{agent.last_line}</span>
        </a>
      </Hold>
    {/if}
  {/each}
  {#if !pending.length && !ended.length}
    <Nothing kind={data.has.agents ? 'empty' : 'loading'} says={data.has.agents ? 'No open question recorded.' : 'Looking for questions'} />
  {/if}
</Card>

<style>
  .reply {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 3px;
    padding: 8px 0;
    color: var(--ink-2);
    border-radius: var(--radius-in);
  }
  .reply .cut { color: var(--ink) }
  .reply .quiet { font-size: max(14px, 0.82em) }
  .question {
    display: grid;
    gap: 10px;
    padding: 6px 10px 12px;
    border-radius: var(--radius-in);
  }
  .by, .blocked {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ember);
  }
  .words {
    font-size: clamp(22px, 5.6cqi, 38px);
    line-height: 1.17;
    letter-spacing: -0.015em;
    text-wrap: balance;
    white-space: pre-wrap;
  }
  .blocked {
    color: var(--steel);
    padding: 6px 10px;
    border-radius: var(--radius-in);
  }
  @container card (max-height: 215px) {
    .words { font-size: clamp(20px, 4.5cqi, 28px) }
    .reply {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 3px;
    padding: 8px 0;
    color: var(--ink-2);
    border-radius: var(--radius-in);
  }
  .reply .cut { color: var(--ink) }
  .reply .quiet { font-size: max(14px, 0.82em) }
  .question { gap: 4px; padding-block: 0 4px }
  }
</style>
