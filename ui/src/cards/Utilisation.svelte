<script lang="ts">
  import { clock } from '../lib/clock.svelte.ts'
  import { data, titleOf } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import { bytes, linesOf, percent } from '../lib/usage.ts'
  import { followLoad, usage } from '../lib/usage.svelte.ts'
  import Glyph from '../parts/Glyph.svelte'
  import Hold from '../parts/Hold.svelte'
  import Hour from '../parts/Hour.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Card from './Card.svelte'

  followLoad()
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
  const most = $derived(load?.agents.toSorted((a, b) => b.cpu - a.cpu)[0])
  const agent = $derived(most && (data.liveById.get(most.agent) ?? most.about))
  let room = $state(0)
  let wide = $state(0)
  let below = $state(0)
  const columns = $derived(wide >= 700 ? 2 : 1)
  const rows = $derived(Math.ceil(meters.length / columns))
  const height = $derived(Math.max(56, Math.floor((room - below) / rows) - 12))
</script>

<Card title="Utilisation">
  <div class="load" bind:clientHeight={room} bind:clientWidth={wide}>
    {#if load}
      <div class="meters" style:--columns={columns}>
        {#each meters as meter, n (meter.name)}
          <div class="reading">
            {#if meter.name === 'Disks' && meter.lines.length}
              <p class="disks">
                {#each meter.lines as disk (disk.name)}
                  {const now = $derived(load.whole.disks.find((d) => d.name === disk.name))}
                  <span class="cut" style:color={disk.colour}>{disk.name} {now ? percent(now.busy) : '–'}</span>
                {/each}
              </p>
            {:else}
              <p>{meter.name}<span>{meter.value === null ? 'Unknown' : percent(meter.value)}</span></p>
            {/if}
            {#if meter.lines.some((line) => line.points.some((p) => p.value !== null))}
              <Hour lines={meter.lines} now={Math.max(clock.now, load.at)} says={meter.name} {height} bare={n + columns < meters.length} />
            {/if}
          </div>
        {/each}
      </div>
      <div bind:clientHeight={below}>
        {#if most && agent && most.cpu > 0 && load.whole.cpu !== null}
          <Hold thing="agent:{agent.id}" line={() => write.agent(agent!)}>
            <a class="row top" {...into(`agent:${agent.id}`)}>
              <span><Glyph state={data.liveById.get(agent.id)?.state ?? 'unknown'} size={16} /><span class="cut">{titleOf(agent)}</span></span>
              <span class="quiet">Most CPU among agents · {percent(most.cpu)}{most.most ? ` · ${most.most[0]}` : ''} · {bytes(most.memory)}</span>
            </a>
          </Hold>
        {/if}
      </div>
    {:else}<Nothing kind="loading" says="Measuring" />{/if}
  </div>
</Card>

<style>
  .load { height: 100% }
  .meters {
    display: grid;
    grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
    gap: 12px 32px;
  }
  .reading {
    display: grid;
    grid-template-columns: 29% minmax(0, 1fr);
    align-items: center;
    gap: 12px;
    min-height: 58px;
  }
  .reading p { font-size: max(14px, 0.85em); color: var(--ink-2) }
  .reading span { display: block; color: var(--ink); font-size: clamp(22px, 5.5cqi, 34px); line-height: 1.15 }
  .disks span { font-size: clamp(14px, 3.5cqi, 20px); line-height: 1.3 }
  .top {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    padding: 10px 0;
    gap: 2px;
    border-radius: var(--radius-in);
  }
  .top > span:first-child { display: flex; gap: 8px; align-items: center }
  .quiet { padding-left: 24px; font-size: max(14px, 0.85em) }
</style>
