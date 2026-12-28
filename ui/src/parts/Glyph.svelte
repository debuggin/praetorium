<script lang="ts">
  // The shape of a state, on a grid of 12: a joint of the one line.
  import { look } from '../lib/heat.ts'
  let { state, size = 12 }: { state: string; size?: number } = $props()
  const { shape, colour } = $derived(look(state))
</script>

<svg width={size} height={size} viewBox="0 0 12 12" style:color="var(--{colour})" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
  {#if shape === 'live'}
    <circle cx="6" cy="6" r="5" stroke="none" fill="currentColor" opacity=".26" /><circle cx="6" cy="6" r="3" stroke="none" fill="currentColor" />
  {:else if shape === 'ring'}
    <circle cx="6" cy="6" r="3.400" />
  {:else if shape === 'dashed'}
    <circle cx="6" cy="6" r="3.600" stroke-dasharray="1.900 1.870" stroke-linecap="butt" />
  {:else if shape === 'half'}
    <circle cx="6" cy="6" r="3.400" /><path d="M6 2.600a3.400 3.400 0 0 1 0 6.800z" fill="currentColor" stroke="none" />
  {:else if shape === 'dot'}
    <circle cx="6" cy="6" r="3" stroke="none" fill="currentColor" />
  {:else if shape === 'bar'}
    <path d="M2.800 6h6.400" />
  {:else}
    <path d="M3 3l6 6M9 3 3 9" />
  {/if}
</svg>

<style>
  svg {
    flex: none;
  }
</style>
