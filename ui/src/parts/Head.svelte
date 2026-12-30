<script lang="ts">
  // The top of every thing in the panel: its state and id, its name, and where else it can be seen.
  import type { Snippet } from 'svelte'
  import { here } from '../lib/picks.svelte.ts'
  import Middle from './Middle.svelte'
  import Chip from './Chip.svelte'
  let { state, id, title, line, facts, ways }: { /** How it is named to an agent. */ line?: () => string; state?: string; id: string; title: string; facts?: Snippet; ways?: { name: string; href: string }[] } = $props()
  $effect(() => {
    const own = line ?? null
    here.line = own
    return () => {
      if (here.line === own) here.line = null
    }
  })
</script>

<header>
  <div class="bar">{#if state}<Chip {state} />{/if}<span class="id shrink"><Middle text={id} /></span></div>
  <h1>{title}</h1>
  {#if facts}<p class="facts">{@render facts()}</p>{/if}
  {#if ways?.length}<div class="bar">{#each ways as way (way.name)}<a class="pill tight" href={way.href}>{way.name}</a>{/each}</div>{/if}
</header>

<style>
  /* The first line sticks to the panel, beyond the end of the header. */
  header { display: contents }
  header > * { margin-bottom: 8px }
  header > :last-child { margin-bottom: 20px }
  .bar:first-child {
    position: sticky;
    z-index: 1;
    top: 1px;
    min-height: var(--heading);
    margin: 1px -10px 0;
    padding-left: 10px;
    background: var(--card);
    border-radius: var(--radius) var(--radius) 0 0;
    flex-wrap: nowrap;
    padding-right: 112px;
  }
  h1 {
    max-width: 44ch;
    overflow-wrap: anywhere;
    text-wrap: pretty;
  }
  .facts {
    color: var(--ink-2);
  }
</style>
