<script lang="ts">
  import type { Mark as Knot } from './lib/data.svelte.ts'
  import type { Period } from './lib/progress.ts'
  import Chip from './parts/Chip.svelte'
  import Course from './parts/Course.svelte'
  import Flow from './parts/Flow.svelte'
  import Graph, { type Dot, type Line } from './parts/Graph.svelte'
  import Heat from './parts/Heat.svelte'
  import Loom from './parts/Loom.svelte'
  import Mark from './parts/Mark.svelte'
  import Pace from './parts/Pace.svelte'

  // Made-up things of a harbour: nothing here comes from a store.
  let seed = 7
  const chance = () => ((seed = (seed * 16807) % 2147483647) / 2147483647)
  const now = Date.now()
  const knots: Knot[] = Array.from({ length: 420 }, () => [now - chance() ** 1.6 * 11.8 * 3_600_000, ['pensum', 'tabula', 'forma'][Math.floor(chance() * 3)], chance() < 0.06 ? 2 + Math.floor(chance() * 3) : 1] as Knot).sort((a, b) => a[0] - b[0])
  const week: Knot[] = Array.from({ length: 2600 }, () => {
    const at = new Date(now - chance() * 28 * 86_400_000)
    at.setHours(Math.min(23, Math.floor(8 + (chance() + chance()) * 7)))
    return [at.getTime(), 'pensum', 1]
  })
  let [left, all] = [0, 0]
  const periods: Period[] = Array.from({ length: 24 }, (_, n) => {
    const opened = Math.round(4 + chance() * 16 * (n < 9 ? 1.7 : 0.7))
    const done = Math.min(left, Math.round(chance() * (n < 6 ? 5 : 17)))
    const dropped = chance() < 0.3 ? 2 : 0
    left += opened - done - dropped
    all += opened
    return { at: now - (23 - n) * 86_400_000, opened, done, dropped, left, all, whole: n > 0 && n < 23 }
  })
  const node = (id: string, title: string, state: string, kind = 'task'): Dot => ({ id, title, state, sub: `${id}  ${kind}`, w: 204, h: 46 })
  const nodes = [
    node('h-3kd2a', 'Fares for children', 'completed'), node('h-9xw4c', 'Decide the winter timetable', 'fresh', 'research'), node('h-5tb8e', 'Sell a ticket in one step', 'claimed'),
    node('h-7qm1f', 'Refund a boat that was called off', 'waiting'), node('h-2vn6g', 'Print tickets on board', 'waiting'), node('h-8rz5h', 'Old kiosk page', 'closed'), node('h-4pc9j', 'Send the ticket by mail', 'open'),
  ]
  const lines: Line[] = [
    { from: 'h-3kd2a', to: 'h-5tb8e' }, { from: 'h-9xw4c', to: 'h-5tb8e' }, { from: 'h-5tb8e', to: 'h-7qm1f', dashed: true }, { from: 'h-5tb8e', to: 'h-2vn6g', dashed: true },
    { from: 'h-9xw4c', to: 'h-4pc9j' }, { from: 'h-8rz5h', to: 'h-4pc9j' },
  ]
  const ways = [
    ['claude', 'home', 'large model', 'pensum', 210, 12], ['claude', 'home', 'large model', 'tabula', 120, 0], ['claude', 'work', 'large model', 'forma', 90, 4],
    ['codex', 'codex', 'other model', 'forma', 70, 0], ['codex', 'codex', 'other model', 'pensum', 34, 0], ['antigravity', 'antigravity', 'third model', 'tabula', 52, 0],
  ].map(([app, account, model, tool, count, fresh]) => ({ app, account, model, tool, count, fresh })) as { app: string; account: string; model: string; tool: string; count: number; fresh: number }[]
  const colours: [string, string][] = [
    ['ember', 'live now, or needs you'], ['warm', 'cooling: today'], ['ash', 'cold: finished'], ['steel', 'blocked, or linked'], ['red', 'failed'], ['dull', 'refused, or not run'],
  ]
  const greys = ['ground', 'well', 'card', 'raised', 'line', 'line-strong', 'ink-3', 'ink-2', 'ink']
</script>

<div class="page">
  <header><Mark name="praetorium" size={34} /><h1>Praetorium</h1><p class="quiet">Shows which AI agents run, what each is doing and what comes next</p></header>
  <section class="card colours">
    <h2>Colour is heat</h2>
    <div class="heat">{#each colours as [name, says] (name)}<div><i style:background="var(--{name})"></i><span>{name}</span><span class="small quiet">{says}</span></div>{/each}</div>
    <div class="greys">{#each greys as name (name)}<div><i style:background="var(--{name})"></i><span class="small quiet">{name}</span></div>{/each}</div>
  </section>
  <section class="card type">
    <p class="number">1,482</p><p class="quiet">items are left</p>
    <h1>Refund a boat that was called off</h1>
    <p>Body text at 14, for reading: tickets are never sold for a boat that has been called off.</p>
    <p class="small quiet">Small and quiet at 12.5, for what stands beside</p>
    <p class="code">h-5tb8e  grep "fn price" src/tickets.rs</p>
  </section>
  <section class="card states">
    <h2>States have a shape as well</h2>
    <div class="bar">{#each ['claimed', 'open', 'waiting', 'fresh', 'completed', 'closed'] as state (state)}<Chip {state} />{/each}</div>
    <div class="bar">{#each ['running', 'idle', 'ended', 'unknown'] as state (state)}<Chip {state} />{/each}</div>
    <div class="bar">{#each ['answered', 'unanswered', 'refused', 'notrun', 'untold', 'failed'] as state (state)}<Chip {state} />{/each}</div>
    <div class="bar gap"><div class="choices"><button class="pill" aria-pressed="true">Board</button><button class="pill">Tree</button></div><input class="field" placeholder="Filter tasks by title" aria-label="Filter tasks by title" /></div>
    <div class="marks">{#each [['claude', 'Claude Code'], ['codex', 'Codex'], ['antigravity', 'Antigravity']] as [key, name] (key)}<span><Mark name={key} size={24} />{name}</span>{/each}</div>
  </section>
  <section class="card graph"><Graph {nodes} {lines} kind="layers" picked="" thingOf={(id) => id} lineOf={(id) => id} onpick={() => {}} /></section>
  <section class="card loom"><h2>The last hours, a knot for each call</h2><Loom marks={knots} /></section>
  <section class="card"><h2>What is left, beside all there is</h2><Course {periods} since={periods[0].at} height={200} /></section>
  <section class="card"><h2>Finished in each day, and opened</h2><Pace {periods} step="day" since={periods[0].at} height={200} /></section>
  <section class="card"><h2>Who asked what</h2><Flow {ways} since={0} /></section>
  <section class="card"><h2>When agents ask</h2><Heat marks={week} /></section>
</div>

<style>
  .page {
    display: grid;
    grid-template-columns: repeat(12, minmax(0, 1fr));
    gap: 16px;
    max-width: 1500px;
    margin: auto;
    padding: 24px;
  }
  header {
    grid-column: 1 / -1;
    display: flex;
    align-items: baseline;
    gap: 16px;
    padding: 0 4px 8px;
  }
  header :global(svg) {
    align-self: center;
  }
  section {
    grid-column: span 6;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 20px 20px;
  }
  .colours,
  .type,
  .states {
    grid-column: span 4;
  }
  .heat {
    display: grid;
    gap: 8px;
  }
  .heat div {
    display: grid;
    grid-template-columns: 24px 64px 1fr;
    align-items: center;
    gap: 12px;
  }
  .heat i {
    width: 22px;
    height: 22px;
    border-radius: 50%;
  }
  .greys {
    display: grid;
    grid-template-columns: repeat(9, 1fr);
    gap: 4px;
  }
  .greys i {
    display: block;
    height: 26px;
    border: 1px solid var(--line);
    border-radius: 6px;
  }
  .greys span {
    font-size: 11.5px;
  }
  .type {
    gap: 8px;
  }
  .type h1 {
    margin-top: 12px;
  }
  .marks {
    display: flex;
    gap: 24px;
    margin-top: auto;
  }
  .marks span {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ink-2);
  }
  .graph {
    grid-column: 1 / -1;
    height: 330px;
    padding: 0;
    background: var(--well);
  }
  .loom {
    grid-column: 1 / -1;
  }
  .loom :global(button) {
    flex: none;
  }
</style>
