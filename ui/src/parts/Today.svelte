<script lang="ts">
  // Today beside a usual day, hour by hour: above the grey line it goes faster than usual, below it slower.
  import { hourOfDay, type Hours } from '../lib/progress.ts'
  import { route } from '../lib/route.svelte.ts'
  import Key from './Key.svelte'
  let { hours, days, now, height: given, least = 90 }: { hours: Hours; days: number; now: number; height?: number; least?: number } = $props()
  let width = $state(400)
  let room = $state(150)
  let chart = $state<HTMLElement>()
  /** The legend takes one line, or more where it is narrow. */
  let above = $state(30)
  $effect(() => {
    void width, room
    const key = chart?.previousElementSibling as HTMLElement
    if (chart) above = key.offsetHeight && Math.max(30, chart.offsetTop - key.offsetTop)
  })
  const height = $derived(given ?? Math.max(least, room - above))
  const [L, R, T, B] = [26, 10, 10, 20]
  const most = $derived(Math.max(4, hours.now, hours.mean[24]))
  const x = (hour: number) => L + (hour / 24) * (width - L - R)
  const y = (n: number) => T + (1 - n / most) * (height - T - B)
  const own = $derived([...hours.today.map((n, hour) => [hour, n]), [hourOfDay(now), hours.now]])
  const line = (points: number[][]) => points.map(([hour, n], k) => `${k ? 'L' : 'M'}${x(hour).toFixed(1)} ${y(n).toFixed(1)}`).join('')
  const end = $derived(own.at(-1)!)
</script>

<div class="today" bind:clientHeight={room}>
<Key of={[['today', 'ember', 'line', 'today'], [days ? `mean of the last ${days === 1 ? 'day' : `${days} days`}` : 'no day before it', 'ash', 'line', 'usual']]} />
<div bind:this={chart} bind:clientWidth={width}>
  <svg {width} {height} role="img" aria-label="Finished today by the hour, beside the days before">
    {#each [0, Math.round(most)] as tick (tick)}<path d="M{L} {y(tick)}H{width}" stroke="var(--line)" /><text x={L - 8} y={y(tick) + 4} text-anchor="end">{tick}</text>{/each}
    {#each [0, 6, 12, 18] as hour (hour)}<text x={x(hour)} y={height - 3}>{hour}:00</text>{/each}
    {#if days && !route.hides().has('usual')}<path d={line(hours.mean.map((n, hour) => [hour, n]))} stroke="var(--ash)" />{/if}
    {#if !route.hides().has('today')}<path d={line(own)} stroke="var(--ember)" stroke-width="2" />
    <circle cx={x(end[0])} cy={y(end[1])} r="8" fill="var(--ember)" opacity=".24" /><circle cx={x(end[0])} cy={y(end[1])} r="4" fill="var(--ember)" />{/if}
  </svg>
</div>
</div>

<style>
  .today {
    height: 100%;
    overflow: hidden;
  }
  svg {
    display: block;
  }
  path {
    fill: none;
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
</style>
