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
