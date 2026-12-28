<script lang="ts" module>
  /** How the lines of a picture are drawn, so that they are told apart by more than their names. */
  export const DASHES = ['', '8 4', '2 4', '10 3 2 3']
</script>

<script lang="ts">
  // Measures of the machine over the last hour, in percent of all it has. A line cools towards the past and glows where it
  // is now; where nothing was told it has a gap. Of one line alone the part that agents have can stand filled below it.
  // Before the first measure it is hatched. Several lines have their names at their ends.
  import { apart, parts, percent } from '../lib/usage.ts'
  import { timeOf } from '../lib/words.ts'
  type Point = { at: number; value: number | null; part?: number }
  let { lines, now, says, part, height = 90 }: { lines: { name: string; points: Point[]; dash?: string }[]; now: number; /** What is measured. */ says: string; /** What the filled part is. */ part?: string; height?: number } = $props()
  const id = $props.id()
  let width = $state(300)
  let over = $state(-1)
  const HOUR = 3_600_000
  const [B, T] = [20, 8]
  const LONGEST = 12
  const cut = (name: string) => (name.length > LONGEST ? `${name.slice(0, LONGEST - 1)}…` : name)
  const several = $derived(lines.length > 1)
  const R = $derived(several ? 18 + Math.max(...lines.map(({ name }) => cut(name).length)) * 6.6 : 9)
  const within = $derived(lines.map((line) => ({ ...line, points: line.points.filter((point) => point.at >= now - HOUR) })))
  const times = $derived([...new Set(within.flatMap(({ points }) => points.filter(({ value }) => value !== null).map(({ at }) => at)))].sort((a, b) => a - b))
  /** Where officina did not run: from a point that says nothing to the next that does. */
  const gaps = $derived.by(() => {
    const told = new Set(times)
    const from = [...new Set(within.flatMap(({ points }) => points.map(({ at }) => at)))].filter((at) => !told.has(at) && at > times[0])
    return from.flatMap((at) => times.find((time) => time > at) ?? []).map((until, n) => ({ from: from[n], until }))
  })
  const x = (at: number) => Math.max(0, 1 - (now - at) / HOUR) * (width - R)
  const y = (value: number) => T + (1 - Math.min(100, value) / 100) * (height - B - T)
  const path = (points: Point[], of: (point: Point) => number) => points.map((point, n) => `${n ? 'L' : 'M'}${x(point.at).toFixed(1)} ${y(of(point)).toFixed(1)}`).join('')
  const area = $derived.by(() => {
    if (!part || several) return ''
    return parts(within[0]?.points ?? []).map((all) => `${path(all, (point) => point.part ?? 0)}L${x(all.at(-1)!.at).toFixed(1)} ${y(0)}L${x(all[0].at).toFixed(1)} ${y(0)}Z`).join('')
  })
  const at = $derived(times[over < 0 ? times.length - 1 : Math.min(over, times.length - 1)])
  const ends = $derived(within.flatMap(({ name, points }) => {
    const point = points.find((point) => point.at === at)
    return point && point.value !== null ? [{ name, value: point.value, part: point.part }] : []
  }))
  const names = $derived(several ? apart(ends.map(({ value }) => y(value) + 4), 12, height - B + 4) : [])
  const told = $derived(at ? `${timeOf(at)}: ${ends.map(({ name, value, part: own }) => `${several ? name : says} ${percent(value)}${part ? `, ${part} ${percent(own ?? 0)}` : ''}`).join(', ')}` : '')
  function move(event: PointerEvent) {
    const area = (event.currentTarget as Element).getBoundingClientRect()
    const time = now - HOUR * (1 - (event.clientX - area.left) / (width - R))
    over = times.reduce((best, at, n) => (Math.abs(at - time) < Math.abs(times[best] - time) ? n : best), 0)
  }
  function key(event: KeyboardEvent) {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key]
    if (!by) return
    event.preventDefault()
    over = Math.max(0, Math.min(times.length - 1, times.indexOf(at) + by))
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
    {#each [0, 50, 100] as tick (tick)}<path d="M0 {y(tick)}H{width - R + 9}" stroke="var(--line)" />{/each}
    {#if times.length}
      {#if x(times[0]) > 12}<rect y={T} width={x(times[0])} height={height - B - T} fill="url(#{id}-hatch)"><title>Not measured</title></rect>{/if}
      {#each gaps as { from, until } (from)}<rect x={x(from)} y={T} width={x(until) - x(from)} height={height - B - T} fill="url(#{id}-hatch)"><title>Not measured</title></rect>{/each}
      {#if area}<path d={area} fill="var(--ash)" opacity=".34" />{/if}
      {#each within as line (line.name)}<path d={parts(line.points).map((all) => path(all, (point) => point.value ?? 0)).join('')} fill="none" stroke="url(#{id}-heat)" stroke-width={several ? 1.5 : 2} stroke-dasharray={several ? line.dash : undefined} stroke-linejoin="round" />{/each}
      {#if over >= 0}<path d="M{x(at)} {T}V{height - B}" stroke="var(--line-strong)" />{/if}
      {#each ends as { name, value }, n (name)}
        {#if !several}<circle cx={x(at)} cy={y(value)} r="8" fill="var(--ember)" opacity=".24" />{/if}<circle cx={x(at)} cy={y(value)} r={several ? 3 : 4} fill="var(--ember)" />
        {#if several}<text x={width - R + 12} y={names[n]}>{cut(name)}</text>{/if}
      {/each}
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
