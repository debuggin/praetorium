<script lang="ts">
  // The way gone in, as one line: each step leads back to where it was.
  import { data } from '../lib/data.svelte.ts'
  import { route, split } from '../lib/route.svelte.ts'
  let { view }: { view: string } = $props()
  function name(thing: string) {
    const [kind, id] = split(thing)
    if (kind === 'task') return data.byId.get(id)?.title ?? id
    if (kind === 'memory') return data.memoryById.get(id)?.text.split(/[.:\n]/)[0] ?? id
    if (kind === 'agent') return data.names.get(id) ?? `Agent ${id.slice(0, 8)}`
    if (kind === 'call') return data.names.get(`call ${id}`) ?? `Call ${id}`
    if (kind === 'plugin') return data.names.get(`plugin ${id}`) ?? (id.split('/').slice(2).join('/') || id)
    if (kind === 'group') return `${id.split(',').length} things together`
    return kind === 'code' ? (id.split('#')[1]?.split(':')[0] ?? id) : id
  }
</script>

<nav class="path" aria-label="The way here">
  {#if route.way.length}<button onclick={() => route.back(0)}>{view}</button>{:else}<h1>{view}</h1>{/if}
  {#each route.way as thing, n (thing)}
    <svg width="26" height="8" aria-hidden="true"><path d="M0 4h20" stroke="var(--line-strong)" stroke-width="1.500" /><circle cx="22" cy="4" r="3" fill="var(--{n === route.way.length - 1 ? 'ember' : 'ash'})" /></svg>
    {#if n === route.way.length - 1}<span class="cut" aria-current="page">{name(thing)}</span>
    {:else}<button class="cut" onclick={() => route.back(n + 1)}>{name(thing)}</button>{/if}
  {/each}
</nav>

<style>
  .path {
    display: flex;
    align-items: center;
    min-width: 0;
    gap: 8px;
    height: 24px;
    padding: 0 4px;
    color: var(--ink-3);
  }
  h1,
  button,
  span {
    font-size: 14px;
    font-weight: 500;
    letter-spacing: 0;
    line-height: 24px;
  }
  h1,
  span {
    color: var(--ink);
  }
  button.cut {
    max-width: 260px;
  }
  span {
    min-width: 0;
  }
  button:hover {
    color: var(--ink);
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
    text-underline-offset: 4px;
  }
  svg {
    flex: none;
  }
</style>
