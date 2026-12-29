<script lang="ts">
  import { question } from '../lib/board.ts'
  import { clock } from '../lib/clock.svelte.ts'
  import { data, titleOf, type Agent } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { into, route } from '../lib/route.svelte.ts'
  import { steady } from '../lib/steady.svelte.ts'
  import { app, lasting, step } from '../lib/words.ts'
  import Glyph from '../parts/Glyph.svelte'
  import Hold from '../parts/Hold.svelte'
  import Mark from '../parts/Mark.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Card from './Card.svelte'

  const agents = $derived(data.live.filter((one) => one.state !== 'ended'))
  const quiet = (one: Agent) => one.state === 'idle' && !data.claimedBy.has(one.id)
  const idle = $derived(agents.filter(quiet))
  const folded = $derived(idle.length > 2 && !route.ask('idle'))
  const visible = $derived(agents.filter((one) => !folded || !quiet(one)).sort((a, b) =>
    Number(quiet(a)) - Number(quiet(b)) || (a.updated ?? Infinity) - (b.updated ?? Infinity)))
  const list = steady(() => visible, (one) => one.id, () => folded)
  const age = (at: number | null) => !at ? '' : clock.now - at < 60_000 ? 'just now' : lasting(clock.now - at)
</script>

<Card title="Agents" {list}>
  <!-- steady retains the place of a departed agent under the pointer. Its old step is no longer current. -->
  {#each list.all as agent (agent.id)}
    {const gone = $derived(!data.liveById.has(agent.id) || data.liveById.get(agent.id)?.state === 'ended')}
    {const ask = $derived(question(agent))}
    {const doing = $derived(agent.doing.at(-1))}
    {const waits = $derived((data.claimedBy.get(agent.id) ?? []).flatMap((item) => item.waits))}
    <Hold thing="agent:{agent.id}" line={() => write.agent(agent)}>
      <a class="row entry" {...into(`agent:${agent.id}`)}>
        <span class="name"><Glyph state={gone ? 'ended' : agent.state} size={16} /><span class="cut">{titleOf(agent)}</span></span>
        <span class="quiet age">{gone ? '' : age(ask?.at ?? doing?.at ?? agent.updated)}</span>
        <span class="detail lines">
          {#if gone}No longer live
          {:else if ask}<span class="asks">Waits for you</span>
          {:else if doing}<span class="code">{step(doing) || doing.tool}</span>
          {:else if agent.turn === 'done'}Ended its turn{agent.last_line ? ` · ${agent.last_line}` : ''}
          {:else if agent.state === 'running'}{agent.latest ?? agent.prompt ?? agent.why}
          {:else}{agent.why}{/if}
          {#if !gone && waits.length}<br />Blocked by {waits.map((id) => data.byId.get(id)?.title ?? id).join(', ')}{/if}
        </span>
        <span class="source"><Mark name={agent.app} size={16} />{app(agent.app)}{agent.project ? ` · ${agent.project}` : ''}
          {#if !gone && !ask && agent.state === 'running'} · {doing?.note ?? doing?.tool ?? 'between steps'}{/if}
        </span>
      </a>
    </Hold>
  {/each}
  {#if idle.length > 2}
    <button class="pill" aria-expanded={!folded} onclick={() => route.set({ idle: folded ? 'show' : '' })}>{folded ? 'Show' : 'Hide'} {idle.length} idle agents</button>
  {/if}
  {#if !agents.length}
    <Nothing kind={data.has.agents ? 'empty' : 'loading'} says={data.has.agents ? (data.state?.unseen ?? 'No live agents.') : 'Looking for agents'} />
  {/if}
</Card>

<style>
  .entry {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px 10px;
    padding: clamp(8px, 1.8cqh, 16px) 10px;
    border-radius: var(--radius-in);
  }
  .name, .source {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .name { font-weight: 500 }
  .detail, .source {
    grid-column: 1 / -1;
    padding-left: 24px;
    color: var(--ink-2);
    font-size: 0.9em;
  }
  .age { font-size: 0.9em }
  .detail { --n: 3 }
  .source { color: var(--ink-3); font-size: max(14px, 0.8em) }
  .asks { color: var(--ember) }
  button { margin-top: 8px }
  @container card (min-height: 650px) {
    .entry { gap: 4px 10px }
  }
  @container card (max-height: 540px) {
    .entry { padding-block: 10px }
  }
  @container card (max-height: 400px) {
    .source { display: none }
  }
</style>
