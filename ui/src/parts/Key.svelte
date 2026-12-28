<script lang="ts">
  // Says which line, bar or dot of a chart is what.
  let { of }: { of: [name: string, colour: string, shape: 'line' | 'bar' | 'hollow'][] } = $props()
</script>

<div class="key small">
  {#each of as [name, colour, shape] (name)}
    <span>
      <svg width="16" height="12" aria-hidden="true">
        {#if shape === 'line'}<path d="M0 6h16" stroke="var(--{colour})" stroke-width="1.500" /><circle cx="8" cy="6" r="3" fill="var(--{colour})" />
        {:else}<rect x="3.500" y="1.500" width="9" height="9" rx="2.500" stroke="var(--{colour})" fill={shape === 'bar' ? `var(--${colour})` : 'none'} />{/if}
      </svg>{name}
    </span>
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
  span {
    display: flex;
    align-items: center;
    gap: 7px;
  }
</style>
