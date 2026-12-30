<script lang="ts">
  import type { ComponentProps } from 'svelte'
  import { hourOfDay, type Pace } from '../lib/progress.ts'
  import { route } from '../lib/route.svelte.ts'
  import { many } from '../lib/words.ts'
  import Key from './Key.svelte'

  let { speed, now }: { speed: Pace; now: number } = $props()
  const series = $derived([
    { name: 'finished', colour: 'ember', hours: speed.done },
    { name: 'opened', colour: 'steel', hours: speed.opened },
  ])
  const key = $derived.by(() => {
    const entries: ComponentProps<typeof Key>['of'] = series.map(({ name, colour }) => [name, colour, 'line', 'today-' + name])
    if (speed.days) for (const { name, colour } of series)
      entries.push(['usual ' + name, 'usual-' + colour, 'dashed', 'usual-' + name])
    return entries
  })
  let width = $state(400)
  let height = $state(150)
  // Hiding a line leaves the others in place. The largest label has room for every digit, also on touch.
  const most = $derived(Math.ceil(Math.max(1, ...series.flatMap(({ hours }) => [hours.now, hours.mean[24]]))))
  const left = $derived(8 + String(most).length * 9)
  const x = (hour: number) => left + (hour / 24) * (width - left - 10)
  const y = (n: number) => 10 + (1 - n / most) * (height - 30)
  const line = (values: number[]) => values.map((n, hour) => `${hour ? 'L' : 'M'}${x(hour).toFixed(1)} ${y(n).toFixed(1)}`).join('')
  const end = $derived(x(hourOfDay(now)))
  const hidden = $derived(route.hides())
</script>

<div class="today">
  <Key of={key} />
  <div class="plot" bind:clientWidth={width} bind:clientHeight={height}>
    <svg {width} {height} role="img" aria-label="Finished and opened today by the hour{speed.days ? `, compared with the last ${many(speed.days, 'full day')}` : ''}">
      {#each [0, most] as tick (tick)}
        <path d="M{left} {y(tick)}H{width}" stroke="var(--line)" />
        <text x={left - 8} y={y(tick) + 4} text-anchor="end">{tick}</text>
      {/each}
      {#each [0, 6, 12, 18] as hour (hour)}<text x={x(hour)} y={height - 3}>{hour}:00</text>{/each}
      {#each series as { name, colour, hours } (name)}
        {#if speed.days && !hidden.has('usual-' + name)}
          <path d={line(hours.mean)} stroke="var(--usual-{colour})" stroke-dasharray="4 2" />
        {/if}
      {/each}
      {#each series as { name, colour, hours } (name)}
        {#if !hidden.has('today-' + name)}
          <path d="{line(hours.today)}L{end} {y(hours.now)}" stroke="var(--{colour})" stroke-width="2" />
          <circle cx={end} cy={y(hours.now)} r="8" fill="var(--{colour})" opacity=".24" />
          <circle cx={end} cy={y(hours.now)} r="4" fill="var(--{colour})" />
        {/if}
      {/each}
    </svg>
  </div>
</div>

<style>
  .today {
    --usual-ember: color-mix(in srgb, var(--ember) 55%, var(--card));
    --usual-steel: color-mix(in srgb, var(--steel) 55%, var(--card));
    display: flex;
    flex-direction: column;
    height: 100%;
    container: today / size;
  }
  .plot {
    flex: 1;
    min-height: 40px;
  }
  svg {
    display: block;
  }
  path {
    fill: none;
    stroke-linejoin: round;
  }
  path:not([stroke-width]) { stroke-width: 1.5 }
  @container today (max-height: 100px) {
    .today :global(.key) { margin-bottom: 0 }
  }
  @container today (max-width: 440px) {
    .today :global(.key) {
      display: grid;
      grid-template-columns: repeat(2, 1fr);
    }
  }
  @container today (max-width: 440px) and (max-height: 160px) {
    .today :global(.key) {
      grid-template-columns: repeat(4, 1fr);
      column-gap: 4px;
    }
    .today :global(.key button) {
      flex-direction: column;
      gap: 0;
      line-height: 1.15;
      text-align: center;
    }
  }
</style>
