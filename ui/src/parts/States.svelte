<script lang="ts">
  // The states that a view shows: each with its shape, its name and how many there are. It is the legend and the filter
  // in one: a click hides that set, a second one brings it back.
  import { word } from '../lib/heat.ts'
  import { route } from '../lib/route.svelte.ts'
  import { brief } from '../lib/usage.ts'
  import { capital, count } from '../lib/words.ts'
  import Glyph from './Glyph.svelte'
  let { of, usual = '' }: { of: { state: string; n: number; name?: string }[]; /** What is hidden when nothing was chosen. */ usual?: string } = $props()
  const hidden = $derived(route.hides(usual))
</script>

<div class="states choice-strip" role="group" aria-label="What is shown">
  <div class="choices">
    {#each of as { state, n, name } (state)}
      {const off = $derived(hidden.has(state))}
      {const full = $derived(count(n))}
      {const short = $derived(brief(n))}
      {const hint = $derived(off ? 'Hidden. A click shows them again' : 'A click hides them')}
      <button class:off aria-pressed={!off} onclick={() => route.flip(state, usual)} data-tip={full.length > short.length ? `${full}\n${hint}` : hint}>
        <Glyph {state} /><span class="name">{name ? capital(name) : word(state)}</span><b>{full.length > short.length ? short : full}</b>
      </button>
    {/each}
  </div>
</div>

<style>
  button {
    display: flex;
    align-items: center;
    gap: 6px;
    height: var(--field-height);
    padding: 0 calc(3ch + 4px);
    border: 1px solid var(--line-strong);
    border-radius: 99px;
    background: var(--raised);
    color: var(--ink-2);
    font-size: 12.5px;
    font-variant-numeric: tabular-nums;
  }
  button:hover {
    border-color: var(--ink-3);
    color: var(--ink);
  }
  b {
    /* Centre the group with three figures. Decimal point and unit extend into the padding
       without moving the icon, word or first digit. */
    width: 3ch;
    text-align: left;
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
