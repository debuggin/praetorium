<script lang="ts">
  // The functions that call one, or that it calls: each is a way in.
  import { asThing, type Site } from '../lib/code.ts'
  import { into } from '../lib/route.svelte.ts'
  let { title, all, root }: { title: string; all: Site[]; root: string } = $props()
</script>

{#if all.length}
  <h2>{title}</h2>
  <div class="rows">
    {#each all as site (site.path + site.line + site.name)}
      <a class="row who" {...into(asThing(`${root}/${site.path}`, site.name))}><span class="code cut">{site.name}</span><span class="small quiet cut push">{site.path}:{site.line}</span></a>
    {/each}
  </div>
{/if}
