<script lang="ts">
  // What is left beside all there is. The line of what is left cools towards the past; where it stands today it glows.
  import type { Period } from '../lib/progress.ts'
  import { count, dayOf } from '../lib/words.ts'
  import Key from './Key.svelte'
  let { periods, unknown = [], height = 230 }: { periods: Period[]; unknown?: [number, number][]; height?: number } = $props()
  const id = $props.id()
  let width = $state(600)
  let over = $state(-1)
  const [L, B, T, R] = [40, 24, 12, 12]
  const most = $derived(Math.max(1, ...periods.map((period) => period.all)))
  const x = (n: number) => L + (periods.length > 1 ? n / (periods.length - 1) : 1) * (width - L - R)
  const y = (value: number) => T + (1 - value / most) * (height - B - T)
  const line = (key: 'left' | 'all') => periods.map((period, n) => `${n ? 'L' : 'M'}${x(n).toFixed(1)} ${y(period[key]).toFixed(1)}`).join('')
  const ticks = $derived([...new Set([0, 0.5, 1].map((part) => Math.round(most * part)))])
  const every = $derived(Math.max(1, Math.ceil(periods.length / Math.max(2, Math.floor(width / 90)))))
  const at = $derived(over < 0 ? periods.length - 1 : over)
  function move(event: PointerEvent) {
    const area = (event.currentTarget as Element).getBoundingClientRect()
    over = Math.max(0, Math.min(periods.length - 1, Math.round(((event.clientX - area.left - L) / (width - L - R)) * (periods.length - 1))))
  }
</script>

<Key of={[['left', 'ember', 'line'], ['all there is', 'steel', 'line']]} />
<div class="course" bind:clientWidth={width}>
  <svg {width} {height} role="img" aria-label="What is left, beside all there is" onpointermove={move} onpointerleave={() => (over = -1)}>
    <defs>
      <linearGradient id="{id}-heat" gradientUnits="userSpaceOnUse" x1={L} x2={width - R} y1="0" y2="0">
        <stop offset="0" stop-color="var(--ash)" /><stop offset=".7" stop-color="var(--warm)" /><stop offset="1" stop-color="var(--ember)" />
      </linearGradient>
      <pattern id="{id}-hatch" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0V7" stroke="var(--line-strong)" /></pattern>
    </defs>
    {#each ticks as tick (tick)}
      <path d="M{L} {y(tick)}H{width}" stroke="var(--line)" />
      <text x={L - 9} y={y(tick) + 4} text-anchor="end">{count(tick)}</text>
    {/each}
    {#each unknown as [from, till] (from)}<rect x={x(from)} y={T} width={x(till) - x(from)} height={height - B - T} fill="url(#{id}-hatch)"><title>Nothing is known of this time</title></rect>{/each}
    {#each periods as period, n (period.at)}
      {#if (periods.length - 1 - n) % every === 0}<text x={x(n)} y={height - 4} text-anchor={n === periods.length - 1 ? 'end' : 'middle'}>{dayOf(period.at)}</text>{/if}
    {/each}
    <path d={line('all')} class="line" stroke="var(--steel)" opacity=".75" />
    <path d={line('left')} class="line" stroke="url(#{id}-heat)" stroke-width="2" />
    {#if periods.length}
      <path d="M{x(at)} {y(periods[at].all)}V{height - B}" stroke="var(--line-strong)" />
      <circle cx={x(at)} cy={y(periods[at].all)} r="3" fill="var(--steel)" />
      <circle cx={x(at)} cy={y(periods[at].left)} r="8" fill="var(--ember)" opacity=".24" /><circle cx={x(at)} cy={y(periods[at].left)} r="4" fill="var(--ember)" />
    {/if}
  </svg>
  {#if over >= 0}
    {const period = $derived(periods[over])}
    <div class="tip card small" style:left="{Math.min(x(over) + 14, width - 176)}px">
      {dayOf(period.at)}<br /><span class="quiet">{count(period.left)} left of {count(period.all)}<br />{count(period.opened)} opened, {count(period.done + period.dropped)} finished</span>
    </div>
  {/if}
</div>

<style>
  .course {
    position: relative;
  }
  svg {
    display: block;
  }
  .line {
    fill: none;
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  .tip {
    position: absolute;
    top: 14px;
    width: 166px;
    padding: 8px 12px;
    pointer-events: none;
  }
</style>
