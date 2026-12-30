<script lang="ts">
  import { data, get, turns } from '../lib/data.svelte.ts'
  import { to } from '../lib/route.svelte.ts'
  import type { Way } from '../lib/ways.ts'
  import { many } from '../lib/words.ts'
  import Flow from '../parts/Flow.svelte'
  import FlowNarrow from '../parts/FlowNarrow.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Card from './Card.svelte'
  let { hours = 24, least = $bindable(0) }: { hours?: number; /** The height that the card needs to show all of it. */ least?: number } = $props()
  /** Beyond this the picture scrolls in its card. */
  const MOST = 460
  /** Below this, as on a phone, the boxes would leave the bands no room. There the page scrolls and not the card. */
  const NARROW = 600
  let found = $state.raw<{ since: number; ways: Way[] } | null>(null)
  let height = $state(236)
  let width = $state(900)
  const narrow = $derived(width < NARROW)
  let flow = $state(0)
  let fill = $state<HTMLElement>()
  // What stands around the picture is always as high as it is now.
  $effect(() => {
    void height
    const [card, content] = [fill?.closest('section'), fill?.parentElement]
    if (flow && card && content) least = (narrow ? flow : Math.min(MOST, flow)) + 8 + card.offsetHeight - content.clientHeight
  })
  const turn = turns()
  $effect(() => {
    void data.calls
    const counts = turn()
    const since = Date.now() - hours * 3_600_000
    get<Way[]>('flow', { since }).then((ways) => counts() && (found = { since, ways }), console.warn)
  })
  const calls = $derived(found?.ways.reduce((sum, way) => sum + way.count, 0) ?? 0)
</script>

<Card pin="chart:asked" title="Who asked what, in the last {hours} hours" link={{ name: many(calls, 'call'), href: to('history', { since: String(found?.since ?? '') }) }}>
  <div class={['fill', { narrow }]} bind:this={fill} bind:clientHeight={height} bind:clientWidth={width}>
    {#if found?.ways.length && narrow}<FlowNarrow ways={found.ways} since={found.since} bind:least={flow} />
    {:else if found?.ways.length}<Flow ways={found.ways} since={found.since} height={Math.max(190, height - 8)} bind:least={flow} />
    {:else}<Nothing kind={found ? 'empty' : 'loading'} says={found ? 'No agent has asked pensum, tabula or forma in this time.' : 'Counting the calls'} />{/if}
  </div>
</Card>

<style>
  .fill {
    height: 100%;
  }
  .narrow {
    height: auto;
  }
</style>
