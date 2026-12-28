<script lang="ts">
  // What is left beside all there is. The line of what is left cools towards the past; where it stands today it glows.
  // The time before it is hatched: of that nothing is told. The scale begins where the lines are, so that they part.
  import type { Period } from '../lib/progress.ts'
  import { route } from '../lib/route.svelte.ts'
  import { count, dayOf } from '../lib/words.ts'
  import Key from './Key.svelte'
  let { periods, since, height = 230 }: { periods: Period[]; /** Since when it is known. */ since: number | null; height?: number } = $props()
  const id = $props.id()
  let width = $state(600)
  let over = $state(-1)
  const [L, B, T, R] = [40, 24, 12, 12]
  const hours = $derived(periods.length > 1 && periods[1].at - periods[0].at < 86_400_000)
  const HATCH = $derived(Math.min(90, width * 0.12))
  const start = $derived(L + HATCH)
  const top = $derived(Math.max(1, ...periods.map((period) => period.all)))
  /** Steps of 1, 2 or 5 and their tens, so that the scale has round numbers. */
  const scale = $derived.by(() => {
    const low = Math.min(...periods.map((period) => period.left))
    const from = low > top / 2 ? low - (top - low) * 0.25 : 0
    const rough = Math.max(1, (top - from) / Math.max(2, Math.floor((height - B - T) / 60)))
    const ten = 10 ** Math.floor(Math.log10(rough))
    const step = [1, 2, 5, 10].map((n) => n * ten).find((n) => n >= rough)!
    const [first, last] = [Math.floor(from / step) * step, Math.ceil(top / step) * step]
    return { first, last, ticks: Array.from({ length: Math.round((last - first) / step) + 1 }, (_, n) => first + n * step) }
  })
  const x = (n: number) => start + (periods.length > 1 ? n / (periods.length - 1) : 1) * (width - start - R)
  const y = (value: number) => T + (1 - (value - scale.first) / (scale.last - scale.first)) * (height - B - T)
  const line = (key: 'left' | 'all') => periods.map((period, n) => `${n ? 'L' : 'M'}${x(n).toFixed(1)} ${y(period[key]).toFixed(1)}`).join('')
  /** Under a line of hours each midnight is named, or some of the hours when there are few. */
  const named = $derived.by(() => {
    const room = Math.max(2, Math.floor((width - start) / 90))
    if (!hours) return periods.flatMap((period, n) => ((periods.length - 1 - n) % Math.ceil(periods.length / room) === 0 ? [{ n, says: dayOf(period.at) }] : []))
    const gap = [1, 2, 3, 6, 12, 24].find((gap) => periods.length / gap <= room) ?? 24
    return periods.flatMap(({ at }, n) => {
      const hour = new Date(at).getHours()
      return hour % gap || x(n) > width - R - 20 ? [] : [{ n, says: hour ? `${hour}:00` : dayOf(at) }]
    })
  })
  const at = $derived(over < 0 ? periods.length - 1 : Math.min(over, periods.length - 1))
  const says = (at: number) => (hours ? `${dayOf(at)}, by ${new Date(at).getHours() + 1}:00` : dayOf(at))
  const shows = (name: string) => !route.hides().has(name)
  function move(event: PointerEvent) {
    const area = (event.currentTarget as Element).getBoundingClientRect()
    over = Math.max(0, Math.min(periods.length - 1, Math.round(((event.clientX - area.left - start) / (width - start - R)) * (periods.length - 1))))
  }
  function key(event: KeyboardEvent) {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key]
    if (!by) return
    event.preventDefault()
    over = Math.max(0, Math.min(periods.length - 1, at + by))
  }
</script>

<Key of={[['left', 'ember', 'line', 'left'], ['all there is', 'steel', 'line', 'all'], [since ? `before ${dayOf(since)}: not known` : 'not known', 'ash', 'hatch']]} />
<div class="course" bind:clientWidth={width}>
  <!-- The arrow keys go through its times as the pointer does. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <svg {width} {height} role="img" tabindex="0" aria-label="What is left, beside all there is{periods.length ? `: ${count(periods[at].left)} of ${count(periods[at].all)}, ${says(periods[at].at)}` : ''}"
    onpointermove={move} onpointerleave={() => (over = -1)} onkeydown={key} onblur={() => (over = -1)}>
    <defs>
      <linearGradient id="{id}-heat" gradientUnits="userSpaceOnUse" x1={start} x2={width - R} y1="0" y2="0">
        <stop offset="0" stop-color="var(--ash)" /><stop offset=".7" stop-color="var(--warm)" /><stop offset="1" stop-color="var(--ember)" />
      </linearGradient>
      <pattern id="{id}-hatch" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0V7" stroke="var(--line-strong)" /></pattern>
    </defs>
    {#each scale.ticks as tick (tick)}
      <path d="M{L} {y(tick)}H{width}" stroke="var(--line)" />
      <text x={L - 8} y={y(tick) + 4} text-anchor="end">{count(tick)}</text>
    {/each}
    <rect x={L} y={T} width={HATCH} height={height - B - T} fill="url(#{id}-hatch)" />
    {#each named as { n, says } (n)}<text x={x(n)} y={height - 4} text-anchor={!hours && n === periods.length - 1 ? 'end' : 'middle'}>{says}</text>{/each}
    {#if shows('all')}<path d={line('all')} class="line" stroke="var(--steel)" />{/if}
    {#if shows('left')}<path d={line('left')} class="line" stroke="url(#{id}-heat)" stroke-width="2" />{/if}
    {#if periods.length}
      <path d="M{x(at)} {T}V{height - B}" stroke="var(--line-strong)" />
      {#if shows('all')}<circle cx={x(at)} cy={y(periods[at].all)} r="3" fill="var(--steel)" />{/if}
      {#if shows('left')}<circle cx={x(at)} cy={y(periods[at].left)} r="8" fill="var(--ember)" opacity=".24" /><circle cx={x(at)} cy={y(periods[at].left)} r="4" fill="var(--ember)" />{/if}
    {/if}
  </svg>
  {#if over >= 0 && periods.length}
    {const period = $derived(periods[at])}
    <div class="tip card small" style:left="{x(at) + 200 > width ? x(at) - 190 : x(at) + 14}px">
      {says(period.at)}<br /><span class="quiet">{count(period.left)} left of {count(period.all)}<br />{count(period.opened)} opened, {count(period.done + period.dropped)} finished</span>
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
    width: 176px;
    padding: 8px 12px;
    pointer-events: none;
  }
</style>
