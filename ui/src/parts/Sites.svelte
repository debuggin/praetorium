<script lang="ts">
  // One thing that forma says of a function, in its words, such as who calls it. Each function in it is a way in.
  import { asThing, type Site, type Told } from '../lib/code.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import Copy from './Copy.svelte'
  import Middle from './Middle.svelte'
  import Hold from './Hold.svelte'
  let { told, root, file }: { told: Told; root: string; /** That of the function that is spoken of. */ file: string } = $props()
  const project = $derived(root.split('/').at(-1)!)
  const path = (site: Site) => site.path || file.slice(root.length + 1)
  const thing = (site: Site) => asThing(`${root}/${path(site)}`, site.name, site.from)
  const line = (site: Site) => write.code(project, path(site), site.from, site.name)
  const lines = (at: string) => (at.includes(':') ? `at ${at}` : `${at.includes(',') ? 'lines' : 'line'} ${at.replaceAll(',', ', ')}`)
</script>

{#if told.sites.length}
  <h2 class="copies">{told.says[0].toUpperCase() + told.says.slice(1)}<Copy all={() => told.sites.map(line)} n={told.sites.length} says="places in code" /></h2>
  <div class="rows">
    {#each told.sites as site, n (n)}
      <Hold thing={thing(site)} line={() => line(site)}><a class="row who" {...into(thing(site))}><span class="code cut">{site.name}</span>{#if site.at || site.how}<span class="small quiet cut">{[site.at && lines(site.at), site.how].filter(Boolean).join(' ')}</span>{/if}<span class="small quiet push shrink"><Middle text="{path(site)}:{site.from}-{site.to}" /></span></a></Hold>
    {/each}
  </div>
{:else}<p class="small quiet">{told.says}</p>{/if}
{#each told.more as more, n (n)}<p class="small quiet">{more}</p>{/each}
