<script lang="ts">
  // How busy one part of the machine is, now and over the last hour.
  import { clock } from '../lib/clock.svelte.ts'
  import { bytes, percent, type Point } from '../lib/usage.ts'
  import { usage } from '../lib/usage.svelte.ts'
  import Hour from '../parts/Hour.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Card from './Card.svelte'
  let { of }: { of: 'cpu' | 'memory' | 'disk' | 'gpu' } = $props()
  const titles = { cpu: 'Processors', memory: 'Memory', disk: 'Disks', gpu: 'Graphics card' }
  const load = $derived(usage.load)
  const whole = $derived(load?.at ? load.whole : null)
  const now = $derived.by((): number | null => {
    if (!whole) return null
    if (of === 'cpu') return whole.cpu
    if (of === 'memory') return whole.memory && (whole.memory[0] / whole.memory[1]) * 100
    return whole[of]?.busy ?? null
  })
  const by = $derived.by(() => {
    const all = load?.agents ?? []
    if (of === 'cpu') return all.reduce((sum, share) => sum + share.cpu, 0)
    if (of === 'memory') return (all.reduce((sum, share) => sum + share.memory, 0) / (whole?.memory?.[1] ?? Infinity)) * 100
    return null
  })
  const points = $derived((load?.hour ?? []).map((point: Point) => ({ at: point.at, value: point[of], part: of === 'cpu' ? point.agents[0] : of === 'memory' ? point.agents[1] : undefined })))
  let height = $state(90)
</script>

<Card title={titles[of]} number={now === null ? undefined : Math.round(now)}>
  {#snippet about()}
    {#if of === 'cpu'}% of {whole?.threads} threads<br />{percent(by ?? 0)} by agents
    {:else if of === 'memory'}% of {bytes(whole?.memory?.[1] ?? 0)}<br />{percent(by ?? 0)} by agents
    {:else if of === 'disk'}% busy: {whole?.disk?.name}<br />{bytes(whole?.disk?.read ?? 0)}/s read, {bytes(whole?.disk?.written ?? 0)}/s written
    {:else}% busy{#if whole?.gpu?.memory}<br />{bytes(whole.gpu.memory)} in use{/if}{/if}
  {/snippet}
  <div class="fill" bind:clientHeight={height}>
    {#if now !== null}<Hour {points} now={Math.max(clock.now, load?.at ?? 0)} says={titles[of]} part={by === null ? undefined : 'agents'} height={Math.max(70, height)} />
    {:else}<Nothing kind={whole ? 'empty' : 'loading'} says={whole ? 'Not available on this machine.' : 'Measuring'} />{/if}
  </div>
</Card>

<style>
  .fill {
    height: 100%;
    overflow: hidden;
  }
</style>
