<script lang="ts">
  // A widget of a plugin, in the card that all have.
  import { plugins, read } from '../lib/plugins.svelte.ts'
  import { to } from '../lib/route.svelte.ts'
  import PluginPlace from '../parts/PluginPlace.svelte'
  import Card from './Card.svelte'
  let { source }: { source: string } = $props()
  const { plugin, name, words } = $derived(read(source.slice('plugin:'.length)))
  const own = $derived(plugins.byKey.get(plugin))
  const page = $derived(own?.pages?.find(({ key }) => key === own.widgets!.find(({ key }) => key === name)?.page))
  let title = $state('')
</script>

<Card title={title || plugins.title(source)} link={page && { name: page.name, href: to(`plugin/${plugin}/${page.key}`, words) }}>
  <PluginPlace {plugin} kind="widgets" {name} {words} title={(text) => (title = text)} />
</Card>
