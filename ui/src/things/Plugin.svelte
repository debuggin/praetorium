<script lang="ts">
  // A detail of a plugin, at the side: `telemetry/trace/<id>`.
  import { data } from '../lib/data.svelte.ts'
  import { plugins, read } from '../lib/plugins.svelte.ts'
  import Head from '../parts/Head.svelte'
  import PluginPlace from '../parts/PluginPlace.svelte'
  let { id }: { id: string } = $props()
  const { plugin, name } = $derived(read(id))
  /** An id may have any sign in it. */
  const own = $derived(id.slice(plugin.length + name.length + 2))
</script>

<Head id={plugins.part(plugin, 'details', name)?.name ?? name} title={data.names.get(`plugin ${id}`) ?? own} />
<PluginPlace {plugin} kind="details" {name} id={own} title={(text) => data.name(`plugin ${id}`, text)} />
