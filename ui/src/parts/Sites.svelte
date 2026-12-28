<script lang="ts">
  // The functions that call one, or that it calls: each is a way in.
  import { asThing, type Site } from '../lib/code.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import Copy from './Copy.svelte'
  import Middle from './Middle.svelte'
  import Hold from './Hold.svelte'
  let { title, all, root }: { title: string; all: Site[]; root: string } = $props()
</script>

{#if all.length}
  <h2 class="copies">{title}<Copy all={() => all.map((site) => write.code(root.split('/').at(-1)!, site.path, site.line, site.name))} n={all.length} says="places in code" /></h2>
  <div class="rows">
    {#each all as site (site.path + site.line + site.name)}
      <Hold thing={asThing(`${root}/${site.path}`, site.name, site.line)} line={() => write.code(root.split('/').at(-1)!, site.path, site.line, site.name)}><a class="row who" {...into(asThing(`${root}/${site.path}`, site.name, site.line))}><span class="code cut">{site.name}</span><span class="small quiet push shrink"><Middle text="{site.path}:{site.line}" /></span></a></Hold>
    {/each}
  </div>
{/if}
