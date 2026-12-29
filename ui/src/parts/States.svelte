<script lang="ts">
  // The states that a view shows: each with its shape, its name and how many there are. It is the legend and the filter
  // in one: a click hides that set, a second one brings it back.
  import { word } from '../lib/heat.ts'
  import { route } from '../lib/route.svelte.ts'
  import { capital, count } from '../lib/words.ts'
  import Glyph from './Glyph.svelte'
  let { of, usual = '' }: { of: { state: string; n: number; name?: string }[]; /** What is hidden when nothing was chosen. */ usual?: string } = $props()
  const hidden = $derived(route.hides(usual))
</script>

<div class="states" role="group" aria-label="What is shown">
  {#each of as { state, n, name } (state)}
    {const off = $derived(hidden.has(state))}
    <button class={{ off }} aria-pressed={!off} onclick={() => route.flip(state, usual)} data-tip={off ? 'Hidden. A click shows them again' : 'A click hides them'}>
      <Glyph {state} /><span class="name">{name ? capital(name) : word(state)}</span><b>{count(n)}</b>
    </button>
  {/each}
</div>

<style>
  .states {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 12px 0 8px;
    border: 1px solid var(--line-strong);
    border-radius: 99px;
    background: var(--raised);
    color: var(--ink-2);
    font-size: 12.5px;
    white-space: nowrap;
  }
  button:hover {
    border-color: var(--ink-3);
    color: var(--ink);
  }
  b {
    color: var(--ink);
    font-weight: 500;
  }
  .off {
    border-color: var(--line);
    border-style: dashed;
    background: none;
    color: var(--ink-3);
  }
  .off .name {
    text-decoration: line-through;
  }
  .off b {
    color: var(--ink-3);
  }
  .off > :global(svg) {
    opacity: 0.4;
  }
</style>
