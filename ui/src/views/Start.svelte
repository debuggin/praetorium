<script lang="ts">
  import { data, finished, get } from '../lib/data.svelte.ts'
  import { course } from '../lib/progress.ts'
  import { to } from '../lib/route.svelte.ts'
  import { count, lasting, many, model } from '../lib/words.ts'
  import Course from '../parts/Course.svelte'
  import Flow from '../parts/Flow.svelte'
  import Heat from '../parts/Heat.svelte'
  import TaskRow from '../parts/TaskRow.svelte'

  let now = $state(Date.now())
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 20_000)
    return () => clearInterval(timer)
  })
  const midnight = $derived(new Date(now).setHours(0, 0, 0, 0))
  const running = $derived(data.live.filter((agent) => agent.state === 'running'))
  const idle = $derived(data.live.filter((agent) => agent.state === 'idle').length)
  const work = $derived(data.tasks.filter((item) => item.kind !== 'epic'))
  const urgent = $derived(
    work.filter((item) => item.state === 'open' && !item.waits.length && item.priority !== null).sort((a, b) => a.priority! - b.priority! || (a.created ?? 0) - (b.created ?? 0)),
  )
  const today = $derived(
    work.filter((item) => finished(item) && (item.states.at(-1)?.[0] ?? 0) >= midnight).sort((a, b) => b.states.at(-1)![0] - a.states.at(-1)![0]),
  )
  const inWork = $derived(work.filter((item) => item.state === 'claimed').length)
  const hot = $derived(urgent.filter((item) => item.priority! < 2).length)
  const all = $derived(course(data.tasks, 'day', now))
  const left = $derived(work.filter((item) => !finished(item)).length)
  const DAY = 86_400_000
  const calls = $derived(data.marks.filter(([at]) => at >= now - DAY).length)
  let ways = $state.raw([])
  $effect(() => {
    void data.calls
    get<never[]>('flow', { since: Date.now() - DAY }).then((found) => (ways = found), console.warn)
  })
</script>

<div class="start scroll">
  <section class="card now">
    <header><h2>At work now</h2><a class="pill tight push" href="#/agents">All agents</a></header>
    <p class="big"><span class="number">{count(running.length)}</span><span class="quiet">{running.length === 1 ? 'agent runs' : 'agents run'}{idle ? `, ${count(idle)} idle` : ''}</span></p>
    <div class="scroll list">
      {#each running as agent (agent.id)}
        <a class="agent" href={to('agents', agent.id)}>
          <span class="cut">{agent.name ?? agent.prompt?.slice(0, 90) ?? agent.id.slice(0, 8)}</span>
          <span class="small quiet">{lasting(now - (agent.started ?? now))}</span>
          <span class="cut small quiet">{model(agent.model)}, {agent.account}</span>
          <span class="small quiet">{many(agent.calls, 'call')}</span>
        </a>
      {:else}
        <p class="quiet">{data.homes.length ? 'No agent is at work.' : 'No home folder of Claude Code, Codex or Antigravity was found on this machine. settings.toml can name one.'}</p>
      {/each}
    </div>
  </section>

  <section class="card flow">
    <header>
      <h2>Who asked what, the last 24 hours</h2>
      <a class="pill tight push" href={to('history', '', { since: String(now - DAY) })}>{many(calls, 'call')}</a>
    </header>
    {#if ways.length}<Flow {ways} since={now - DAY} />{:else}<p class="quiet">No agent has asked pensum, tabula or forma since yesterday at this time.</p>{/if}
  </section>

  <section class="card urgent">
    <header><h2>Can start now, the most urgent first</h2><a class="pill tight push" href="#/tasks">{many(urgent.length, 'task')}</a></header>
    {#if data.tasksAway}<p class="quiet">{data.tasksAway}</p>{/if}
    <p class="big"><span class="number" class:ember={hot > 0}>{count(hot)}</span><span class="quiet">of priority 0 or 1, {count(inWork)} in work</span></p>
    <div class="scroll list">{#each urgent.slice(0, 30) as item (item.id)}<TaskRow {item} href={to('tasks', item.id, { project: item.project })} />{/each}</div>
  </section>

  <section class="card left">
    <header><h2>What is left, in all projects</h2><a class="pill tight push" href="#/progress">Progress</a></header>
    <p class="big"><span class="number">{count(left)}</span><span class="quiet">of {many(work.length, 'item')}</span></p>
    {#if all.periods.length > 1}<Course periods={all.periods} height={172} />{/if}
  </section>

  <section class="card done">
    <header><h2>Finished today</h2></header>
    <p class="big"><span class="number">{count(today.length)}</span><span class="quiet">{count(all.periods.at(-1)?.opened ?? 0)} opened</span></p>
    <div class="scroll list">{#each today as item (item.id)}<TaskRow {item} href={to('tasks', item.id, { project: item.project })} />{:else}<p class="quiet">Nothing yet.</p>{/each}</div>
  </section>

  <section class="card heat">
    <header><h2>When agents ask, the last 90 days</h2></header>
    <Heat marks={data.marks} />
  </section>
</div>

<style>
  .start {
    display: grid;
    grid-template-columns: minmax(290px, 1fr) minmax(0, 1.25fr) minmax(0, 1.1fr);
    grid-template-rows: minmax(330px, 1fr) minmax(290px, 1fr);
    gap: 14px;
    height: 100%;
  }
  .flow {
    grid-column: span 2;
  }
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: 16px 18px;
  }
  .now {
    background:
      radial-gradient(120% 90% at 0 0, color-mix(in srgb, var(--ember) 20%, transparent), transparent 62%),
      linear-gradient(165deg, var(--card-top), var(--card) 46%);
  }
  .urgent {
    order: 1;
  }
  .left {
    order: 2;
  }
  .done {
    order: 3;
  }
  .heat {
    order: 4;
    grid-column: 1 / -1;
  }
  .big {
    display: flex;
    align-items: baseline;
    gap: 12px;
    margin-bottom: 12px;
  }
  .number {
    font-size: 58px;
  }
  .ember {
    color: var(--ember);
  }
  .list {
    flex: 1;
    margin: 0 -8px;
    padding: 0 8px;
  }
  .agent {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 0 12px;
    padding: 7px 10px;
    margin: 0 -10px;
    border-radius: 10px;
  }
  .agent:hover {
    background: var(--raised);
  }
  @media (max-width: 1150px) {
    .start {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
      grid-template-rows: none;
      grid-auto-rows: 380px;
    }
    .flow {
      grid-column: 1 / -1;
      order: -1;
    }
    .heat {
      grid-row: span 1;
    }
  }
</style>
