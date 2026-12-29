<script lang="ts">
  import { paths } from './Icon.svelte'
  import { look } from '../lib/heat.ts'
  let { state: of, size = 12, tone }: { state: string; size?: number; /** In the place of the colour of its state: the shape says the state. */ tone?: string } = $props()
  const { shape, colour, icon } = $derived(look(of))
  const side = $derived(icon ? Math.max(16, size) : size)
  // What was hot a moment ago cools: the old heat gives way over the new shape.
  let was = ''
  let cooling = $state(0)
  $effect.pre(() => {
    if (was && was !== of && look(was).shape === 'live') cooling++
    was = of
  })
</script>

<svg width={side} height={side} viewBox={icon ? '0 0 20 20' : '0 0 12 12'} style:color="var(--{tone ?? colour})" fill="none" stroke="currentColor" stroke-width={icon ? 1.5 : 1.6} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if icon}
    <path d={paths[icon]} />
  {:else if shape === 'live'}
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
  {#key cooling}{#if cooling && !icon}<circle class="cools" cx="6" cy="6" r="5" fill="var(--ember)" stroke="none" />{/if}{/key}
</svg>

<style>
  svg {
    flex: none;
  }
  .cools {
    animation: cool calc(var(--travel) * 3) var(--ease) forwards;
  }
  @keyframes cool {
    to {
      opacity: 0;
    }
  }
</style>
