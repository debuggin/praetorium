<script lang="ts">
  // The tokens of each day. A click on a day narrows the lists to it; the days that the lists speak of are brighter.
  import { brief } from '../lib/usage.ts'
  import { dayOf } from '../lib/words.ts'
  type Day = { at: number; value: number; says: string }
  let { days, since, until, first, pick, height = 170 }: { days: Day[]; since: number; until: number; /** Since when records are there. */ first: number | null; pick: (at: number) => void; height?: number } = $props()
  const id = $props.id()
  let width = $state(600)
  const [B, T] = [22, 20]
  const most = $derived(Math.max(1, ...days.map((day) => day.value)))
  const step = $derived(width / Math.max(1, days.length))
  const bar = $derived(Math.min(24, Math.max(3, step * 0.5)))
  const h = (value: number) => (value ? Math.max(2, (value / most) * (height - B - T)) : 0)
  const every = $derived(Math.max(1, Math.ceil(64 / step)))
  const unknown = $derived(first === null ? days.length : days.filter((day) => day.at < first - 86_400_000).length)
</script>

<div bind:clientWidth={width} class="days">
  <svg {width} {height} aria-label="Tokens by day" role="group">
    <defs><pattern id="{id}-hatch" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><path d="M0 0V7" stroke="var(--line)" /></pattern></defs>
    {#if unknown}<rect y={T} width={unknown * step} height={height - B - T} fill="url(#{id}-hatch)" />{/if}
    <path d="M0 {height - B + 0.5}H{width}" stroke="var(--line)" />
    {#each days as day, n (day.at)}
      {const today = $derived(n === days.length - 1)}
      {const within = $derived(day.at >= since && day.at < until)}
      {const middle = $derived((n + 0.5) * step)}
      <g role="button" tabindex={day.value ? 0 : -1} aria-label="{dayOf(day.at)}: {day.says}" aria-pressed={within && until - since < 90_000_000} data-tip="{dayOf(day.at)}: {day.says}" class={{ within, today }}
        onclick={() => day.value && pick(day.at)} onkeydown={(event) => (event.key === 'Enter' || event.key === ' ') && (event.preventDefault(), pick(day.at))}>
        <rect x={n * step} width={step} y="0" {height} fill="transparent" />
        <rect class="bar" x={middle - bar / 2} width={bar} y={T} height={height - B - T} rx={Math.min(4, bar / 2)} style:clip-path="inset({height - B - T - h(day.value)}px 0 0 0 round {Math.min(4, bar / 2)}px)" />
        {#if step > 44 && day.value}<text x={middle} y={height - B - h(day.value) - 6} text-anchor="middle">{brief(day.value)}</text>{/if}
        {#if (days.length - 1 - n) % every === 0}<text x={today ? width : middle} y={height - 5} text-anchor={today ? 'end' : 'middle'}>{dayOf(day.at)}</text>{/if}
      </g>
    {/each}
  </svg>
</div>

<style>
  svg {
    display: block;
  }
  g {
    cursor: pointer;
  }
  .bar {
    fill: var(--line-strong);
    transition: clip-path var(--travel) var(--ease);
  }
  .within .bar {
    fill: var(--ash);
  }
  g:hover .bar {
    fill: var(--ink-3);
  }
  .today .bar {
    fill: var(--warm);
  }
  .today.within .bar {
    fill: var(--ember);
  }
</style>
