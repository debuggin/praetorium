<script lang="ts">
  import type { Call } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import { app, lasting, when, whole } from '../lib/words.ts'
  import Glyph from './Glyph.svelte'
  import Hold from './Hold.svelte'
  /** `by` is left out where it is plain who called. */
  let { call, by = true }: { call: Call; by?: boolean } = $props()
</script>

<Hold thing="call:{call.n}" line={() => write.call(call)}>
  <a class="row call" {...into(`call:${call.n}`)}>
    <Glyph state={call.outcome === 'open' ? 'unanswered' : call.outcome} />
    <time class="small quiet" title={whole(call.at)}>{when(call.at)}</time>
    <span class="tool">{call.tool}<b>{call.name}</b></span>
    <span class="cut code args">{call.args.replace(/\s+/g, ' ')}</span>
    {#if by}<span class="cut by">{call.by ?? call.agent.slice(0, 8)}<span class="quiet">{call.model ?? app(call.app)}</span></span>{/if}
    <span class="small quiet took">{lasting(call.took)}</span>
  </a>
</Hold>

<style>
  .call {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 34px;
    padding: 0 12px;
    border-radius: 9px;
    content-visibility: auto;
    contain-intrinsic-height: 34px;
  }
  time {
    flex: 0 0 88px;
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
    flex: 0 1 250px;
    text-align: right;
  }
  .by span {
    margin-left: 8px;
  }
  .took {
    flex: 0 0 52px;
    text-align: right;
  }
  @container list (max-width: 700px) {
    .by {
      display: none;
    }
  }
</style>
