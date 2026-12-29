<script lang="ts">
  // A page of a plugin.
  import { read } from '../lib/plugins.svelte.ts'
  import { route, wordsOf } from '../lib/route.svelte.ts'
  import PluginPlace from '../parts/PluginPlace.svelte'
  const { plugin, name } = read(route.view.slice('plugin/'.length))
  const words = $derived(wordsOf(route.now.words))
</script>

<div class="view"><PluginPlace {plugin} kind="pages" {name} {words} /></div>
