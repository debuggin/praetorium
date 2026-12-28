<script lang="ts">
  // On a phone the thing that is chosen in a graph stands below it: what it is, and what it is joined to, each a way to go
  // on in the graph. The whole of it is one tap further.
  import { route } from '../lib/route.svelte.ts'
  import Chip from './Chip.svelte'
  import Glyph from './Glyph.svelte'
  import Icon from './Icon.svelte'
  type Row = { thing: string; name: string; state: string }
  let { id, title, state, groups, go, empty = 'Nothing is linked to it.', height = $bindable(0) }: { id: string; title: string; state: string; groups: { name: string; all: Row[] }[]; /** Goes on to one of them in the graph. */ go: (thing: string) => void; empty?: string; height?: number } = $props()
</script>

<section class="card near" aria-label="The chosen one" bind:offsetHeight={height}>
  <!-- Another thing has a chip of its own, or its glyph would cool from the state of the one before. -->
  <div class="top">{#key id}<Chip {state} />{/key}<span class="id">{id}</span>
    <button class="pill tight push" onclick={() => route.set({ whole: 'yes' })}>Open</button>
    <button class="out" onclick={() => route.back(0)} aria-label="Close"><Icon name="close" /></button></div>
  <div class="scroll">
    <h2>{title}</h2>
    {#each groups as { name, all } (name)}
      {#if all.length}
        <p class="small quiet">{name} {all.length}</p>
        {#each all as row (row.thing)}<button class="row to" onclick={() => go(row.thing)}><Glyph state={row.state} /><span class="lines">{row.name}</span></button>{/each}
      {/if}
    {/each}
    {#if groups.every(({ all }) => !all.length)}<p class="small quiet">{empty}</p>{/if}
  </div>
</section>

<style>
  .near {
    position: absolute;
    z-index: 4;
    inset: auto 0 0;
    display: flex;
    flex-direction: column;
    max-height: 46%;
    padding: 4px 4px 0 14px;
    border-color: var(--line-strong);
    border-radius: var(--radius) var(--radius) 0 0;
    box-shadow: 0 -8px 24px color-mix(in srgb, var(--ground) 60%, transparent);
  }
  .top {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    min-height: 48px;
  }
  .out {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    color: var(--ink-3);
  }
  .scroll {
    padding: 0 10px 12px 0;
  }
  h2 {
    font-size: 17px;
    line-height: 1.3;
  }
  p {
    margin-top: 10px;
  }
  .to {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 6px 0;
    border-radius: var(--radius-in);
  }
</style>
