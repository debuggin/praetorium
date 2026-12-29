<script lang="ts">
  // A page of a plugin.
  import { read } from '../lib/plugins.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import PluginPlace from '../parts/PluginPlace.svelte'
  const { plugin, name } = read(route.view.slice('plugin/'.length))
  const words = $derived.by(() => {
    const { way, whole, board, ...own } = Object.fromEntries(route.now.words)
    return own
  })
</script>

<div class="view"><PluginPlace {plugin} kind="pages" {name} {words} /></div>
