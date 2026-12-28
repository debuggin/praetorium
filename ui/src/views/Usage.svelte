<script lang="ts">
  // How loaded the machine is and by whom, and which account still has room and what uses it up.
  import { keep } from '../lib/route.svelte.ts'
  import { follow } from '../lib/usage.svelte.ts'
  import Limits from '../cards/Limits.svelte'
  import Loaded from '../cards/Loaded.svelte'
  import Meter from '../cards/Meter.svelte'
  import Spent from '../cards/Spent.svelte'
  import Tokens from '../cards/Tokens.svelte'
  follow()
</script>

<div class="page scroll" {@attach keep('page')}>
  {#each ['cpu', 'memory', 'disk', 'gpu'] as const as of (of)}<div class="low"><Meter {of} /></div>{/each}
  <div class="half high"><Loaded /></div>
  <div class="half high"><Limits /></div>
  <div class="wide"><Tokens /></div>
  {#each ['model', 'project', 'task', 'agent'] as const as by (by)}<div class="half high"><Spent {by} /></div>{/each}
  <p class="wide small quiet note">
    A program counts to the agent that started it, directly or through others. Subagents of Claude Code run inside their main agent, and what they start counts there.
    Tokens are as the apps recorded them with each response. A response that is recorded several times counts once. A task has those of the agent that had claimed it, and of the agents that one started, to within five minutes.
    Limits are as the apps report them; none is estimated from tokens.
  </p>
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
  .half {
    grid-column: span 2;
  }
  .wide {
    grid-column: 1 / -1;
  }
  .note {
    max-width: 90ch;
    padding: 0 4px 12px;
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
