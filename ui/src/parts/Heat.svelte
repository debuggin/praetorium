<script lang="ts">
  // When the calls fall in the week, in the time of this machine. The hour that is now glows.
  import type { Mark } from '../lib/data.svelte.ts'
  import { many } from '../lib/words.ts'
  let { marks }: { marks: Mark[] } = $props()
  const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
  const cells = $derived.by(() => {
    const cells = days.map(() => new Array<number>(24).fill(0))
    for (const [at] of marks) {
      const time = new Date(at)
      cells[(time.getDay() + 6) % 7][time.getHours()]++
    }
    return cells
  })
  const most = $derived(Math.max(1, ...cells.flat()))
  const now = $derived((void marks, new Date()))
  const isNow = (day: number, hour: number) => (now.getDay() + 6) % 7 === day && now.getHours() === hour
</script>

<div class="heat" role="img" aria-label="Calls by weekday and hour">
  {#each days as day, d (day)}
    <span class="small quiet">{day}</span>
    {#each cells[d] as n, hour (hour)}
      <i class={{ now: isNow(d, hour) }} style:--a="{n ? 14 + 86 * Math.sqrt(n / most) : 0}%" data-tip="{day} {hour}:00, {many(n, 'call')}"></i>
    {/each}
  {/each}
  <span></span>
  {#each [0, 6, 12, 18] as hour (hour)}<span class="hour small quiet">{hour}:00</span>{/each}
</div>

<style>
  .heat {
    display: grid;
    grid-template-columns: 34px repeat(24, minmax(0, 1fr));
    gap: 3px;
    grid-template-rows: repeat(7, minmax(16px, 1fr)) auto;
    align-items: center;
    flex: 1;
    min-height: 0;
  }
  i {
    align-self: stretch;
    border-radius: 4px;
    background: color-mix(in srgb, var(--ash) var(--a), var(--raised));
  }
  .now {
    background: color-mix(in srgb, var(--ember) max(35%, var(--a)), var(--raised));
    outline: 1px solid var(--ember);
    outline-offset: 1px;
  }
  .hour {
    grid-column: span 6;
  }
</style>
