<script lang="ts">
  // The way back to how a view was when one came in. It is offered only when something was changed, and is a step like
  // any other: back undoes it.
  import { route } from '../lib/route.svelte.ts'
  let { opened = false }: { /** Whether an opened thing counts as a change as well. */ opened?: boolean } = $props()
</script>

{#if route.changed(opened)}
  <button class="pill tight" onclick={() => route.startOver()} data-tip="Everything as it was when you came here. Back undoes it">Start over</button>
{/if}

<style>
  .pill {
    background: var(--card);
  }
</style>
