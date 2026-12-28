<script lang="ts">
  import type { Call } from '../lib/data.svelte.ts'
  import { look } from '../lib/heat.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import { app, asked, lasting, when, whole } from '../lib/words.ts'
  import Glyph from './Glyph.svelte'
  import Hold from './Hold.svelte'
  /** `by` is left out where it is plain who called, `what` where it is plain what was asked. */
  let { call, by = true, what = true }: { call: Call; by?: boolean; what?: boolean } = $props()
</script>

<Hold thing="call:{call.n}" line={() => write.call(call)}>
  <a class="row call" {...into(`call:${call.n}`)}>
    <Glyph state={call.outcome} />
    <time class="small quiet" data-tip={whole(call.at)}>{when(call.at)}</time>
    <span class="tool">{call.tool}<b>{call.name}</b></span>
    {#if what}<span class="lines args">{asked(call.args)}</span>{/if}
    {#if by}<span class={['lines by', { alone: !what }]} data-tip={call.model ?? app(call.app)}>{call.by ?? call.agent.slice(0, 8)}</span>{/if}
    <span class="small quiet took">{look(call.outcome).colour === 'dull' ? look(call.outcome).word : lasting(call.took)}</span>
  </a>
</Hold>

<style>
  .call {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 34px;
    padding: 6px 12px;
    border-radius: var(--radius-in);
    content-visibility: auto;
    contain-intrinsic-height: auto 34px;
  }
  time {
    flex: 0 0 92px;
  }
  .tool {
    flex: 0 0 132px;
    color: var(--ink-3);
  }
  b {
    margin-left: 6px;
    font-weight: 500;
    color: var(--ink);
  }
  .args {
    flex: 1;
    color: var(--ink-2);
  }
  .by {
    flex: 0 0 170px;
    text-align: right;
  }
  .alone {
    flex: 1;
    text-align: left;
  }
  .took {
    flex: 0 0 52px;
    text-align: right;
  }
  @container list (max-width: 700px) {
    .by:not(.alone) {
      display: none;
    }
  }
</style>
