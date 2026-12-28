<script lang="ts">
  // How busy the disks are, now and over the last hour: a line for each, and its name and number in the tone of its line.
  import { clock } from '../lib/clock.svelte.ts'
  import { phone } from '../lib/phone.ts'
  import { tones } from '../lib/tones.ts'
  import { bytes, linesOf, percent } from '../lib/usage.ts'
  import { usage } from '../lib/usage.svelte.ts'
  import Hour from '../parts/Hour.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Card from './Card.svelte'
  const load = $derived(usage.load?.at ? usage.load : null)
  const now = $derived(load?.whole.disks ?? [])
  const lines = $derived.by(() => {
    const all = linesOf(load?.hour ?? [], now.map(({ name }) => name))
    const own = tones(all.length)
    return all.map((line, n) => ({ ...line, colour: `var(--${own[n]})` }))
  })
  const of = (name: string) => now.find((one) => one.name === name)
  /** With one colon, also when its name ends with one. */
  const called = (name: string) => `${name.replace(/:$/, '')}:`
  const busy = (name: string) => (of(name) ? `${Math.round(of(name)!.busy)}%` : '–')
  const says = (name: string) => {
    const disk = of(name)
    return disk ? `${called(name)} ${percent(disk.busy)}, ${bytes(disk.read)}/s read, ${bytes(disk.written)}/s written` : `${called(name)} not there now`
  }
  let height = $state(90)
</script>

{#if phone.current}
  <!-- Lines that cross could not be told apart on a phone: there each disk has its own below the other. -->
  <Card title="Disks">
    {#each lines as line, n (line.name)}
      <p class="disk" data-tip={says(line.name)}><b style:color={line.colour}>{called(line.name)} {busy(line.name)}</b>{#if of(line.name)}<span class="small quiet">{bytes(of(line.name)!.read)}/s read, {bytes(of(line.name)!.written)}/s written</span>{/if}</p>
      <Hour lines={[line]} now={Math.max(clock.now, load?.at ?? 0)} says={called(line.name)} height={n < lines.length - 1 ? 64 : 76} bare={n < lines.length - 1} />
    {:else}<Nothing kind={load ? 'empty' : 'loading'} says={load ? 'This is not told here.' : 'Measuring'} />{/each}
  </Card>
{:else}
<Card title="Disks">
  {#snippet numbers()}
    <p class={['disks', { many: lines.length > 3 }]} data-tip={lines.map(({ name }) => says(name)).join('\n')}>
      {#each lines as { name, colour } (name)}
        <span style:color={colour}><span class="name">{called(name)}</span> {busy(name)}</span>
      {/each}
    </p>
  {/snippet}
  <div class="fill" bind:clientHeight={height}>
    {#if lines.length}<Hour {lines} now={Math.max(clock.now, load?.at ?? 0)} says="Disks" height={Math.max(70, height)} />
    {:else}<Nothing kind={load ? 'empty' : 'loading'} says={load ? 'This is not told here.' : 'Measuring'} />{/if}
  </div>
</Card>
{/if}

<style>
  .disk {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 0 12px;
    margin-top: 8px;
  }
  .disk b {
    font-weight: 500;
  }
  .fill {
    height: 100%;
    overflow: hidden;
  }
  /* As high as the number and its words in the cards beside it. */
  .disks {
    display: flex;
    flex-wrap: wrap;
    align-content: center;
    gap: 0 16px;
    min-width: 0;
    min-height: 41px;
    font-size: 19px;
    font-weight: 500;
    line-height: 1.1;
    white-space: nowrap;
  }
  .disks > span {
    display: flex;
    gap: 0.3em;
    min-width: 0;
    max-width: 100%;
  }
  .many {
    font-size: 14px;
    line-height: 1.4;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
