<script lang="ts">
  import { data, get } from '../lib/data.svelte.ts'
  import { to } from '../lib/route.svelte.ts'
  import { many } from '../lib/words.ts'
  import Flow from '../parts/Flow.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Card from './Card.svelte'
  let { hours = 24 }: { hours?: number } = $props()
  type Way = { app: string; account: string | null; model: string | null; tool: string; count: number; fresh: number }
  let found = $state.raw<{ since: number; ways: Way[] } | null>(null)
  let height = $state(236)
  $effect(() => {
    void data.calls
    const since = Date.now() - hours * 3_600_000
    get<Way[]>('flow', { since }).then((ways) => (found = { since, ways }), console.warn)
  })
  const calls = $derived(found?.ways.reduce((sum, way) => sum + way.count, 0) ?? 0)
</script>

<Card title="Who asked what, the last {hours} hours" link={{ name: many(calls, 'call'), href: to('history', { since: String(found?.since ?? '') }) }}>
  <div class="fill" bind:clientHeight={height}>
    {#if found?.ways.length}<Flow ways={found.ways} since={found.since} height={Math.max(200, height - 4)} />
    {:else}<Nothing kind={found ? 'empty' : 'loading'} says={found ? 'No agent has asked pensum, tabula or forma in this time.' : 'Counting the calls'} />{/if}
  </div>
</Card>

<style>
  .fill {
    height: 100%;
  }
</style>
