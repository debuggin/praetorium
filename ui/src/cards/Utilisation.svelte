<script lang="ts">
  import { clock } from '../lib/clock.svelte.ts'
  import { linesOf, percent } from '../lib/usage.ts'
  import { usage } from '../lib/usage.svelte.ts'
  import Hour from '../parts/Hour.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Card from './Card.svelte'

  const load = $derived(usage.load?.at ? usage.load : null)
  const meters = $derived.by(() => {
    if (!load) return []
    const { whole, hour } = load
    const metric = (name: string, key: 'cpu' | 'memory' | 'gpu', value: number | null) =>
      ({ name, value, lines: [{ name, colour: undefined, points: hour.map((point) => ({ at: point.at, value: point[key] })) }] })
    const disks = linesOf(hour, whole.disks.map((disk) => disk.name))
    return [
      metric('Processors', 'cpu', whole.cpu),
      metric('Memory', 'memory', whole.memory && whole.memory[1] ? 100 * whole.memory[0] / whole.memory[1] : null),
      { name: 'Disks', value: null, lines: disks },
      metric('Graphics card', 'gpu', whole.gpu?.busy ?? null),
    ]
  })
  /** Between two disks, and what the number of one takes with the space before it, in heights of its line. */
  const [GAP, VALUE] = [20, 2.7]
  /** The least height of a graph below the disks, with the gap between. */
  const LEAST = 26
  let wide = $state(0)
  const columns = $derived(wide >= 700 ? 2 : 1)
  const rows = $derived(Math.ceil(meters.length / columns))
  let high = $state(0)
  /** How high the name and the number of a meter are, and in the letters of the disks their longest name and all names together. */
  let said = $state(0)
  let widest = $state(0)
  let names = $state(0)
  /** The disks stand in columns beside their graph, as the other meters do. Where they would need more height there than the
      other rows can leave them, they have the whole width, above it; and where that is not enough either, as on a phone with
      many of them and one very long name, two at least stand beside each other: the end of the name gives way, and the
      tooltip has it. */
  const stand = $derived.by(() => {
    const count = meters.find(({ name }) => name === 'Disks')?.lines.length ?? 0
    if (!count || !names) return ''
    const line = names / count
    const left = high - (rows - 1) * (said + 12)
    const whole = (wide - 32 * (columns - 1)) / columns
    const needs = (width: number) => Math.ceil(count / Math.floor((width + GAP) / (widest + VALUE * line + GAP))) * line
    if (needs(Math.max(84, 0.29 * whole)) <= left) return ''
    return needs(whole) + LEAST <= left ? 'above' : 'above tight'
  })
  /** The room each graph has: what the words beside it and the other rows leave. */
  const heights = $state([0, 0, 0, 0])
</script>

<Card title="Utilisation">
  <div class="load" bind:clientWidth={wide} bind:clientHeight={high}>
    {#if load}
      <div class="meters" style:--columns={columns}>
        {#each meters as meter, n (meter.name)}
          <div class={['reading', meter.name === 'Disks' && stand]}>
            {#if meter.name === 'Disks' && meter.lines.length}
              <p class={['disks', { many: meter.lines.length > 3 }]} style:--widest="{widest + 1}px">
                <span class="widest" aria-hidden="true"><span bind:clientWidth={widest} bind:clientHeight={names}>{#each meter.lines as disk (disk.name)}<span>{disk.name}</span>{/each}</span></span>
                {#each meter.lines as disk (disk.name)}
                  {const now = $derived(load.whole.disks.find((d) => d.name === disk.name))}
                  <span class="disk" style:color={disk.colour}><span class="cut">{disk.name}</span>{' '}<span>{now ? percent(now.busy) : '–'}</span></span>
                {/each}
              </p>
            {:else}
              <p bind:clientHeight={() => said, (height) => n || (said = height)}>{meter.name}<span>{meter.value === null ? 'Unknown' : percent(meter.value)}</span></p>
            {/if}
            <div class="graph" bind:clientHeight={heights[n]}>
              {#if meter.lines.some((line) => line.points.some((p) => p.value !== null))}
                <Hour lines={meter.lines} now={Math.max(clock.now, load.at)} says={meter.name} height={heights[n]} bare={n + columns < meters.length} />
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {:else}<Nothing kind="loading" says="Measuring" />{/if}
  </div>
</Card>

<style>
  .load { height: 100% }
  /* The rows share the height of the card. One with many disks takes what their names need, and the others have the rest. */
  .meters {
    display: grid;
    grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
    grid-auto-rows: minmax(min-content, 1fr);
    gap: 12px 32px;
    height: 100%;
  }
  .reading {
    display: grid;
    grid-template-columns: minmax(min-content, max(84px, 29%)) minmax(0, 1fr);
    align-items: center;
    gap: 12px;
  }
  .reading p { font-size: max(14px, 0.85em); color: var(--ink-2) }
  .reading p:not(.disks) { overflow-wrap: normal }
  .reading p:not(.disks) > span { display: block; color: var(--ink); font-size: clamp(22px, 5.5cqi, 34px); line-height: 1.15 }
  /* Every disk has as much room as the one with the longest name, and its number as much as the longest number needs. So
     names and numbers stand below each other, and nothing moves when a number changes. */
  .reading .disks {
    --value: 5ch;
    position: relative;
    display: grid;
    grid-template-columns: repeat(auto-fill, min(var(--most, 100%), calc(var(--widest) + 0.4em + var(--value))));
    gap: 0 20px;
    font-size: clamp(14px, 3.5cqi, 20px);
    line-height: 1.3;
  }
  .disk { display: grid; grid-template-columns: minmax(0, 1fr) var(--value); gap: 0.4em }
  .disk > :last-child { text-align: right; white-space: nowrap }
  /* Only there to be measured. */
  .widest { position: absolute; visibility: hidden; width: 0; height: 0; overflow: clip; white-space: nowrap }
  .widest span { display: block; width: max-content }
  .above { grid-template: auto minmax(24px, 1fr) / minmax(0, 1fr); gap: 2px }
  .tight .disks { --most: calc(50% - 10px) }
  /* It takes no height of its own: the row gives it. */
  .graph { position: relative; align-self: stretch; overflow: clip }
  .graph > :global(.hour) { position: absolute; inset: 0 }
  @container card (max-height: 400px) {
    .reading .many { font-size: 14px }
  }
  @container card (max-height: 400px) and (max-width: 740px) {
    .meters { gap: 8px 32px }
    .reading p:not(.disks) > span { font-size: 24px }
  }
  @container card (max-height: 300px) and (max-width: 740px) {
    .meters { gap: 4px 32px }
    .reading p { font-size: 14px }
    .reading p:not(.disks) { display: flex; flex-wrap: wrap; align-items: baseline; gap: 0 8px }
    .reading p:not(.disks) > span { font-size: 18px }
    .reading .disks { font-size: 14px }
  }
</style>
