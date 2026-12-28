<script lang="ts">
  // How loaded the machine is and by whom, and which account still has room and what uses it up.
  import { keep } from '../lib/route.svelte.ts'
  import { follow } from '../lib/usage.svelte.ts'
  import Disks from '../cards/Disks.svelte'
  import Limits from '../cards/Limits.svelte'
  import Loaded from '../cards/Loaded.svelte'
  import Meter from '../cards/Meter.svelte'
  import Spent from '../cards/Spent.svelte'
  import Tokens from '../cards/Tokens.svelte'
  follow()
</script>

<div class="page scroll" {@attach keep('page')}>
  {#each ['cpu', 'memory'] as const as of (of)}<div class="low"><Meter {of} /></div>{/each}
  <div class="low"><Disks /></div>
  <div class="low"><Meter of="gpu" /></div>
  <div class="half tall"><Loaded /></div>
  <div class="half tall"><Limits /></div>
  <div class="wide"><Tokens /></div>
  {#each ['model', 'project', 'task', 'agent'] as const as by (by)}<div class="half high"><Spent {by} /></div>{/each}
  <div class="wide small quiet notes">
    <p>A program counts to the agent that started it, directly or through others. Subagents of Claude Code run inside their main agent, and what they start counts there.</p>
    <p>Tokens are those that the apps recorded with each answer. An answer that stands in several records counts once.</p>
    <p>A task has those of the agent that had claimed it, and of the agents that one started, to within five minutes.</p>
    <p>Limits are what the apps themselves tell when praetorium asks them; none is worked out from tokens, since the makers do not publish how.</p>
  </div>
</div>

<style>
  .page {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    grid-auto-rows: max-content;
    gap: 12px;
    height: 100%;
    overflow-x: hidden;
  }
  .page > div {
    display: grid;
    min-width: 0;
  }
  .low {
    height: 226px;
  }
  .high {
    height: 380px;
  }
  /* As high as the accounts need, and so is the card beside it. */
  .tall {
    min-height: 380px;
  }
  .half {
    grid-column: span 2;
  }
  .wide {
    grid-column: 1 / -1;
  }
  .page > .notes {
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 230px), 1fr));
    gap: 8px 32px;
    padding-bottom: 12px;
  }
  @container place (max-width: 1080px) {
    .page {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  @container place (max-width: 760px) {
    .half {
      grid-column: 1 / -1;
    }
  }
  @container place (max-width: 480px) {
    .low {
      grid-column: 1 / -1;
    }
  }
</style>
