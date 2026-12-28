<script lang="ts">
  // The one panel beside every view: the last thing of the way, with the few facts that matter first.
  import { keep, route, split } from '../lib/route.svelte.ts'
  import { here } from '../lib/picks.svelte.ts'
  import Agent from '../things/Agent.svelte'
  import Call from '../things/Call.svelte'
  import Code from '../things/Code.svelte'
  import Group from '../things/Group.svelte'
  import Memory from '../things/Memory.svelte'
  import Project from '../things/Project.svelte'
  import Task from '../things/Task.svelte'
  import { phone } from '../lib/phone.ts'
  import Copy from './Copy.svelte'
  import Icon from './Icon.svelte'

  const kinds = { agent: Agent, call: Call, code: Code, group: Group, memory: Memory, project: Project, task: Task }
  const whole = $derived(route.ask('whole') === 'yes')
</script>

<aside class={['panel', { whole }]} aria-label="The chosen {split(route.last)[0]}">
  <div class="card base"></div>
  <div class="card surface"></div>
  <div class="words">
    <div class="tools">
      {#if here.line}<Copy line={here.line} pin={/^(task|memory|agent):/.test(route.last) ? route.last : undefined} />{/if}
      <button class="widen" onclick={() => route.set({ whole: whole ? '' : 'yes' })} aria-label={whole ? 'Beside the view' : 'Over the whole width'} data-tip={whole ? 'Beside the view' : 'Over the whole width'}><Icon name={whole ? 'less' : 'more'} /></button>
      <button onclick={() => (whole && phone.current ? route.set({ whole: '' }) : route.back(route.way.length - 1))} aria-label="One step out" data-tip="One step out, Escape"><Icon name="close" /></button>
    </div>
    {#key route.last}
      {const [kind, id] = $derived(split(route.last))}
      {const Thing = $derived(kinds[kind])}
      <!-- The keyboard comes here when it opens something. -->
      <div class="scroll inner" tabindex="-1" {@attach keep(`panel ${route.last}`)}>
        {#if Thing}<Thing {id} />{/if}
      </div>
    {/key}
  </div>
</aside>

<style>
  .panel {
    position: relative;
    flex: 0 0 clamp(400px, 36vw, 640px);
    min-width: 0;
  }
  .whole {
    flex: 1 1 100%;
  }
  .base,
  .surface,
  .words,
  .inner {
    position: absolute;
    inset: 0;
  }
  .surface {
    transform-origin: 0 0;
    will-change: transform;
  }
  .inner {
    outline: none;
    padding: 16px 20px 24px;
  }
  .whole .inner {
    padding-inline: max(20px, calc(50% - 480px));
  }
  .tools {
    position: absolute;
    z-index: 2;
    top: 12px;
    right: 14px;
    display: flex;
    gap: 4px;
  }
  .tools button {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: var(--radius-in);
    background: var(--card);
    color: var(--ink-3);
  }
  .tools button:hover {
    background: var(--raised);
    color: var(--ink);
  }
  @media (max-width: 1000px) {
    .panel {
      flex: 1 1 100%;
    }
  }
</style>
