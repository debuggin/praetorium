<script lang="ts">
  // What stands where nothing can be shown: a line that has not reached its joint. It says why, and what to do.
  import type { Snippet } from 'svelte'
  let { kind, says, children }: { kind: 'loading' | 'empty' | 'failed'; says: string; children?: Snippet } = $props()
</script>

<div class="nothing {kind}" role={kind === 'failed' ? 'alert' : 'status'}>
  <svg width="112" height="30" viewBox="0 0 112 30" fill="none" aria-hidden="true">
    <circle cx="8" cy="15" r="4" fill="var(--{kind === 'loading' ? 'ember' : 'ash'})" />
    {#if kind === 'failed'}
      <path d="M14 15h32M66 15h32" stroke="var(--line-strong)" stroke-width="1.500" /><path d="M52 11l8 8m0-8-8 8" stroke="var(--red)" stroke-width="1.700" stroke-linecap="round" />
    {:else}
      <path d="M14 15h82" stroke="var(--line-strong)" stroke-width="1.500" stroke-dasharray="5 5" />
    {/if}
    <circle cx="104" cy="15" r="4.500" stroke="var(--line-strong)" stroke-width="1.500" />
  </svg>
  <p>{says}</p>
  {@render children?.()}
</div>

<style>
  .nothing {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 16px;
    min-height: 130px;
    height: 100%;
    padding: 24px 20px;
    color: var(--ink-2);
    text-align: center;
  }
  p {
    max-width: 52ch;
    overflow-wrap: anywhere;
  }
  /* What is there within a moment needs no word that it is being fetched. */
  .loading {
    animation: come 1ms 350ms both;
  }
  @keyframes come {
    from {
      opacity: 0;
    }
  }
</style>
