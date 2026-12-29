<script lang="ts">
  // Says which line, bar or dot of a chart is what. With a name of its own a part is a switch: a click hides it.
  import { route } from '../lib/route.svelte.ts'
  import { capital } from '../lib/words.ts'
  let { of }: { of: [says: string, colour: string, shape: 'line' | 'dashed' | 'dotted' | 'dot' | 'bar' | 'hollow' | 'hatch', name?: string, value?: string][] } = $props()
</script>

{#snippet part(says: string, colour: string, shape: string)}
  <svg width="16" height="12" aria-hidden="true">
    {#if shape === 'line'}<path d="M0 6h16" stroke="var(--{colour})" stroke-width="1.500" /><circle cx="8" cy="6" r="3" fill="var(--{colour})" />
    {:else if shape === 'dashed'}<path d="M0 6h16" stroke="var(--{colour})" stroke-width="1.500" stroke-dasharray="4 2" />
    {:else if shape === 'dotted'}<path d="M0 6h16" stroke="var(--{colour})" stroke-width="1.500" stroke-dasharray="1.5 3" />
    {:else if shape === 'dot'}<circle cx="4" cy="6" r="2" fill="var(--{colour})" /><circle cx="12" cy="6" r="4" fill="var(--{colour})" />
    {:else if shape === 'hatch'}<path d="M1 10l4-8M6 10l4-8M11 10l4-8" stroke="var(--{colour})" />
    {:else}<rect x="3.500" y="1.500" width="9" height="9" rx="2.500" stroke="var(--{colour})" fill={shape === 'bar' ? `var(--${colour})` : 'none'} />{/if}
  </svg><span class="name">{capital(says)}</span>
{/snippet}

<div class="key small">
  {#if of.some((part) => part[3])}
    <div class="choice-strip">
      <div class="choices">
        {#each of as [says, colour, shape, name, value] (name ?? says)}
          {#if name}<button class="marked" aria-pressed={!route.hides().has(name)} onclick={() => route.flip(name)}>{@render part(says, colour, shape)}{#if value}<span class="value">{value}</span>{/if}</button>{/if}
        {/each}
      </div>
    </div>
  {/if}
  {#each of as [says, colour, shape, name] (name ?? says)}
    {#if !name}<span>{@render part(says, colour, shape)}</span>{/if}
  {/each}
</div>

<style>
  .key {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin-bottom: 8px;
    color: var(--ink-2);
  }
  .key > span,
  button {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .value {
    width: 6ch;
    text-align: left;
  }
  button svg {
    justify-self: end;
  }
  button:hover {
    color: var(--ink);
  }
  button[aria-pressed='false'] {
    color: var(--ink-3);
    text-decoration: line-through;
  }
  button[aria-pressed='false'] svg {
    opacity: 0.35;
  }
</style>
