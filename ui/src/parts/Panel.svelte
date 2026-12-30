<script lang="ts">
  // The one panel beside every view: the last thing of the way, with the few facts that matter first.
  import { keep, route, split } from '../lib/route.svelte.ts'
  import { here } from '../lib/picks.svelte.ts'
  import { comes } from '../lib/move.ts'
  import Agent from '../things/Agent.svelte'
  import Call from '../things/Call.svelte'
  import Code from '../things/Code.svelte'
  import Group from '../things/Group.svelte'
  import Memory from '../things/Memory.svelte'
  import Plugin from '../things/Plugin.svelte'
  import Project from '../things/Project.svelte'
  import Task from '../things/Task.svelte'
  import { phone } from '../lib/phone.ts'
  import Copy from './Copy.svelte'
  import Icon from './Icon.svelte'

  let { on, style }: { /** What it lies on: what it says stays while it goes. */ on: Record<string, boolean>; style?: string } = $props()
  const kinds = { agent: Agent, call: Call, code: Code, group: Group, memory: Memory, plugin: Plugin, project: Project, task: Task }
  const whole = $derived(route.ask('whole') === 'yes')
</script>

<aside class={['panel', on, { whole }]} {style} transition:comes aria-label="The chosen {split(route.last)[0]}">
  <div class="card base"></div>
  <div class="words">
    <div class="tools">
      {#if here.line}<Copy line={here.line} pin={/^(task|memory|agent):/.test(route.last) ? route.last : undefined} />{/if}
      <button class="widen" onclick={() => route.set({ whole: whole ? '' : 'yes' })} aria-label={whole ? 'Beside the view' : 'Over the whole width'} data-tip={whole ? 'Beside the view' : 'Over the whole width'}><Icon name={whole ? 'less' : 'more'} /></button>
      <button onclick={() => (whole && phone.current ? route.set({ whole: '' }) : route.back(route.way.length - 1))} aria-label="One step out" data-tip="One step out" data-shortcut="Escape"><Icon name="close" /></button>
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
  /* It stands at the right edge of the page, over what is there. A view leaves it the room beside itself (App), a board does
     not: there it is a card over the others, on their lines (views/Board tells them). It goes out over the right edge. */
  .panel {
    --heading: 50px;
    --right: 0px;
    --away-x: calc(100% + var(--right) + var(--page-right));
    position: absolute;
    z-index: 3;
    inset: 0 var(--right) 0 auto;
    width: var(--panel);
    /* Always a layer of its own: else its letters would be drawn another way once it stands. */
    will-change: translate;
  }
  .whole {
    width: 100%;
  }
  .over {
    --right: 12px;
    inset-block: max(12px, env(safe-area-inset-top)) 12px;
  }
  .over.whole {
    width: calc(100% - var(--left) - 12px);
  }
  .board {
    --right: var(--b-right);
    inset-block: var(--b-top) var(--b-bottom);
    width: min(var(--b-room), max(var(--least), var(--b-wide)));
  }
  .board.whole {
    width: var(--b-room);
  }
  .board .base {
    border-radius: calc(var(--radius) * var(--b-scale));
  }
  .base,
  .words,
  .inner {
    position: absolute;
    inset: 0;
  }
  .inner {
    outline: none;
    padding: 0 20px 24px;
  }
  .whole .inner {
    padding-inline: max(20px, calc(50% - 480px));
  }
  .tools {
    position: absolute;
    z-index: 2;
    top: 1px;
    height: var(--heading);
    align-items: center;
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
    .panel:not(.over, .board) {
      width: 100%;
    }
    /* What leads back to the board stays in reach. */
    .over {
      bottom: var(--low);
      width: calc(100% - var(--left) - 12px);
    }
    .board {
      --right: var(--space);
      inset-block: var(--space);
      width: calc(100% - 2 * var(--space));
    }
    .board .base {
      border-radius: var(--radius);
    }
  }
</style>
