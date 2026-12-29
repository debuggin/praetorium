<script lang="ts">
  // What every row is held by: it gives it the copy glyph, lets it be chosen with others, and moves with it.
  import type { Snippet } from 'svelte'
  import { holds, picks } from '../lib/picks.svelte.ts'
  import Copy from './Copy.svelte'
  let { thing, line, children }: { thing: string; line: () => string; children: Snippet } = $props()
  let near = $state(false)
  // A finger does not hover: where a screen can be touched the glyph is always there.
  const touch = matchMedia('(any-pointer: coarse)').matches
</script>

<!-- The glyph is made when the pointer or the keyboard is there: a list may have thousands of rows. -->
<div class={['hold', { picked: picks.has.has(thing) }]} role="presentation" data-move={thing} {@attach holds({ thing, line: () => line() })}
  onpointerenter={() => (near = true)} onpointerleave={() => (near = false)} onfocusin={() => (near = true)} onfocusout={(event) => (near = event.currentTarget.contains(event.relatedTarget as Node))}>
  {@render children()}
  {#if near || touch}<Copy {line} pin={/^(task|memory|agent):/.test(thing) ? thing : undefined} />{/if}
</div>

<style>
  /* The signs at the end of a row, copy and pin, are of one size and stand beside each other; what a finger needs is said
     once for both. Of its place a finger's sign shows only the inner part, so that it stands apart from those of the next
     rows as well. */
  .hold {
    --wide: 30px;
    --high: 26px;
    --air: 0px;
    --apart: 1px;
  }
  .hold > :global(:is(.copy, .pin)) {
    position: absolute;
    top: 50%;
    right: 4px;
    min-width: var(--wide);
    height: var(--high);
    border: var(--air) solid transparent;
    border-radius: calc(8px + var(--air));
    background: var(--raised);
    background-clip: padding-box !important;
    translate: 0 -50%;
  }
  .hold > :global(.pin) {
    right: calc(4px + var(--wide) + var(--apart));
    width: var(--wide);
  }
  /* A page opened from a board is used by finger, whatever else the machine has. */
  :global(.over) .hold { --wide: 44px; --high: 44px; --air: 4px; --apart: 0px }
  :global(#app .over) .hold > :global(.row) { padding-right: 52px !important }
  @media (pointer: coarse) {
    .hold { --wide: 44px; --high: 44px; --air: 4px; --apart: 0px }
  }
  /* Where they are always there, the words end before them. */
  @media (any-pointer: coarse) {
    :global(#app) .hold:has(> :global(.pin)) > :global(.row) { padding-right: calc(8px + 2 * var(--wide) + var(--apart)) !important }
  }
  @media (pointer: coarse) and (min-width: 641px) and (min-height: 501px) {
    /* In a narrow column the two buttons would cover the middle of the task link. */
    :global(#app .column) .hold:has(> :global(.pin)) > :global(.row) { margin-right: 92px; padding-right: 4px !important }
  }
  /* On a phone the panel has them, and the words of the row need the room. */
  @media (max-width: 640px), (max-height: 500px) and (pointer: coarse) {
    .hold:not(:global(.large *)) > :global(.pin) { display: none }
    :global(#app) .hold:not(:global(.large *)):has(> :global(.pin)) > :global(.row) { padding-right: 12px !important }
  }
</style>
