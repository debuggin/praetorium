<script lang="ts">
  // One measure of the machine over the last hour, in percent of all it has. The line cools towards the past and glows
  // where it is now; below it, filled, the part of it that agents have. Before the first measure it is hatched.
  import { timeOf } from '../lib/words.ts'
  import { percent } from '../lib/usage.ts'
  let { points, now, says, part, height = 90 }: { points: { at: number; value: number | null; part?: number }[]; now: number; /** What is measured. */ says: string; /** What the filled part is. */ part?: string; height?: number } = $props()
  const id = $props.id()
  let width = $state(300)
  let over = $state(-1)
  const HOUR = 3_600_000
  const [B, T, R] = [20, 8, 9]
  const known = $derived(points.filter((point): point is { at: number; value: number; part?: number } => point.value !== null && point.at >= now - HOUR))
  const x = (at: number) => Math.max(0, 1 - (now - at) / HOUR) * (width - R)
  const y = (value: number) => T + (1 - Math.min(100, value) / 100) * (height - B - T)
  const line = (of: (point: (typeof known)[number]) => number) => known.map((point, n) => `${n ? 'L' : 'M'}${x(point.at).toFixed(1)} ${y(of(point)).toFixed(1)}`).join('')
  const area = $derived(part && known.length ? `${line((point) => point.part ?? 0)}L${x(known.at(-1)!.at).toFixed(1)} ${y(0)}L${x(known[0].at).toFixed(1)} ${y(0)}Z` : '')
  const at = $derived(over < 0 ? known.length - 1 : Math.min(over, known.length - 1))
  const point = $derived(known[at])
  const told = $derived(point ? `${timeOf(point.at)}: ${says} ${percent(point.value)}${part ? `, ${part} ${percent(point.part ?? 0)}` : ''}` : '')
  function move(event: PointerEvent) {
    const area = (event.currentTarget as Element).getBoundingClientRect()
    const time = now - HOUR * (1 - (event.clientX - area.left) / (width - R))
    over = known.reduce((best, point, n) => (Math.abs(point.at - time) < Math.abs(known[best].at - time) ? n : best), 0)
  }
  function key(event: KeyboardEvent) {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key]
    if (!by) return
    event.preventDefault()
    over = Math.max(0, Math.min(known.length - 1, at + by))
  }
</script>

<div class="hour" bind:clientWidth={width}>
  <!-- The arrow keys go through its times as the pointer does. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <svg {width} {height} role="img" tabindex="0" aria-label="{says} over the last hour. {told}" onpointermove={move} onpointerleave={() => (over = -1)} onkeydown={key} onblur={() => (over = -1)}>
    <defs>
      <linearGradient id="{id}-heat" gradientUnits="userSpaceOnUse" x1="0" x2={width - R} y1="0" y2="0">
        <stop offset="0" stop-color="var(--ash)" /><stop offset=".7" stop-color="var(--warm)" /><stop offset="1" stop-color="var(--ember)" />
      </linearGradient>
      <pattern id="{id}-hatch" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0V7" stroke="var(--line)" /></pattern>
    </defs>
    {#each [0, 50, 100] as tick (tick)}<path d="M0 {y(tick)}H{width}" stroke="var(--line)" />{/each}
    {#if known.length}
      {#if x(known[0].at) > 12}<rect y={T} width={x(known[0].at)} height={height - B - T} fill="url(#{id}-hatch)"><title>Not measured</title></rect>{/if}
      {#if area}<path d={area} fill="var(--ash)" opacity=".34" />{/if}
      <path d={line((point) => point.value)} fill="none" stroke="url(#{id}-heat)" stroke-width="2" stroke-linejoin="round" />
      {#if over >= 0}<path d="M{x(point.at)} {T}V{height - B}" stroke="var(--line-strong)" />{/if}
      <circle cx={x(point.at)} cy={y(point.value)} r="8" fill="var(--ember)" opacity=".24" /><circle cx={x(point.at)} cy={y(point.value)} r="4" fill="var(--ember)" />
    {/if}
    {#if over >= 0}<text x="0" y={height - 4}>{told}</text>
    {:else}<text x="0" y={height - 4}>an hour ago</text><text x={width - R} y={height - 4} text-anchor="end">now</text>{/if}
  </svg>
</div>

<style>
  .hour {
    min-width: 0;
  }
  svg {
    display: block;
  }
</style>
