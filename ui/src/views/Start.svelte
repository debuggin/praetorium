<script lang="ts">
  import { data, finished, get } from '../lib/data.svelte.ts'
  import { course } from '../lib/progress.ts'
  import { into, keep, to } from '../lib/route.svelte.ts'
  import { lasting, many, model } from '../lib/words.ts'
  import Course from '../parts/Course.svelte'
  import Flow from '../parts/Flow.svelte'
  import Glyph from '../parts/Glyph.svelte'
  import Heat from '../parts/Heat.svelte'
  import Mark from '../parts/Mark.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Num from '../parts/Num.svelte'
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
  const ended = (item: (typeof work)[number]) => item.states.at(-1)?.[0] ?? 0
  const free = $derived(work.filter((item) => item.state === 'open' && !item.waits.length).sort((a, b) => (a.priority ?? 9) - (b.priority ?? 9) || (a.created ?? 0) - (b.created ?? 0)))
  const urgent = $derived(free.filter((item) => item.priority !== null && item.priority < 2))
  const today = $derived(work.filter((item) => finished(item) && ended(item) >= midnight).sort((a, b) => ended(b) - ended(a)))
  const all = $derived(course(data.tasks, 'day', now))
  const left = $derived(work.filter((item) => !finished(item)).length)
  const DAY = 86_400_000
  const calls = $derived(data.marks.filter(([at]) => at >= now - DAY).length)
  let ways = $state.raw<never[] | null>(null)
  $effect(() => {
    void data.calls
    get<never[]>('flow', { since: Date.now() - DAY }).then((found) => (ways = found), console.warn)
  })
  let room = $state(236)
  let low = $state(200)
</script>

<div class="start scroll" {@attach keep('start')}>
  <section class="card">
    <header><h2>At work now</h2><a class="pill tight push" href="#/agents">All agents</a></header>
    <p class="big"><span class="number"><Num of={running.length} /></span><span class="quiet">{running.length === 1 ? 'agent runs' : 'agents run'}{idle ? `, ${idle} idle` : ''}</span></p>
    <div class="scroll list">
      {#each running as agent (agent.id)}
        <a class="row agent" {...into(`agent:${agent.id}`)} data-move="agent:{agent.id}">
          <Glyph state="running" /><span class="cut">{agent.name ?? agent.prompt?.slice(0, 90) ?? agent.id.slice(0, 8)}</span>
          <span class="small quiet home"><Mark name={agent.app} size={13} />{model(agent.model)}</span>
          <span class="small quiet time">{lasting(now - (agent.started ?? now))}</span>
        </a>
      {:else}
        <Nothing kind={data.has.agents ? 'empty' : 'loading'} says={!data.has.agents ? 'Looking who is at work' : data.state?.homes.length ? 'No agent is at work.' : 'No home folder of Claude Code, Codex or Antigravity was found on this machine. The file settings.toml can name one.'} />
      {/each}
    </div>
  </section>

  <section class="card wide">
    <header><h2>Who asked what, the last 24 hours</h2><a class="pill tight push" href={to('history', { since: String(now - DAY) })}>{many(calls, 'call')}</a></header>
    <div class="fill" bind:clientHeight={room}>
      {#if ways?.length}<Flow {ways} since={now - DAY} height={Math.max(200, room - 4)} />
      {:else}<Nothing kind={ways ? 'empty' : 'loading'} says={ways ? 'No agent has asked pensum, tabula or forma since yesterday at this time.' : 'Counting the calls'} />{/if}
    </div>
  </section>

  <section class="card">
    <header><h2>Can start now, the most urgent first</h2><a class="pill tight push" href="#/tasks">{data.has.tasks ? many(free.length, 'item') : 'Tasks'}</a></header>
    {#if data.tasksAway || !data.has.tasks}
      <Nothing kind={data.tasksAway ? 'failed' : 'loading'} says={data.tasksAway ?? 'Asking pensum'} />
    {:else}
      <p class="big"><span class="number"><Num of={urgent.length} /></span><span class="quiet">of priority 0 or 1</span></p>
      <div class="scroll list">{#each free.slice(0, 40) as item (item.id)}<TaskRow {item} bare />{:else}<Nothing kind="empty" says="Nothing can start: all is claimed, finished or waits." />{/each}</div>
    {/if}
  </section>

  <section class="card">
    <header><h2>What is left, in all projects</h2><a class="pill tight push" href="#/progress">Progress</a></header>
    <p class="big"><span class="number"><Num of={left} /></span><span class="quiet">of {many(work.length, 'item')}</span></p>
    <div class="fill" bind:clientHeight={low}>{#if all.periods.length > 1}<Course periods={all.periods} height={Math.max(110, low - 32)} />{/if}</div>
  </section>

  <section class="card">
    <header><h2>Finished today</h2></header>
    <p class="big"><span class="number"><Num of={today.length} /></span><span class="quiet">and {many(all.periods.at(-1)?.opened ?? 0, 'item')} opened</span></p>
    <div class="scroll list">{#each today as item (item.id)}<TaskRow {item} bare />{:else}{#if data.has.tasks}<Nothing kind="empty" says="Nothing is finished yet today." />{/if}{/each}</div>
  </section>

  <section class="card full"><header><h2>When agents ask, the last 90 days</h2></header><Heat marks={data.marks} /></section>
</div>

<style>
  .start {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    grid-template-rows: minmax(340px, 1.05fr) minmax(300px, 1fr) 214px;
    gap: 12px;
    height: 100%;
    container-type: inline-size;
  }
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: 14px 18px;
  }
  .wide {
    grid-column: span 2;
  }
  .full {
    grid-column: 1 / -1;
  }
  .big {
    display: flex;
    align-items: baseline;
    gap: 12px;
    margin-bottom: 12px;
  }
  .list,
  .fill {
    flex: 1;
    min-height: 0;
  }
  .fill {
    overflow: hidden;
  }
  .list {
    margin: 0 -10px;
  }
  .agent {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 10px;
    border-radius: 9px;
  }
  .agent .cut {
    flex: 1;
  }
  .home {
    display: flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }
  .time {
    flex: 0 0 78px;
    text-align: right;
  }
  @media (max-width: 1150px) {
    .start {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      grid-template-rows: none;
      grid-auto-rows: 360px;
    }
    .wide {
      grid-column: 1 / -1;
    }
  }
  @media (max-width: 700px) {
    .start {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
