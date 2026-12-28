<script lang="ts">
  // Who loads the machine: the agents, each with all programs it started, and the rest as one.
  import { data, titleOf } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { steady } from '../lib/steady.svelte.ts'
  import { bytes, percent, type Share } from '../lib/usage.ts'
  import { usage } from '../lib/usage.svelte.ts'
  import { many } from '../lib/words.ts'
  import Glyph from '../parts/Glyph.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import ShareRow from '../parts/ShareRow.svelte'
  import Card from './Card.svelte'
  const list = steady(() => usage.shares, (share) => share.agent)
  const load = $derived(usage.load?.at ? usage.load : null)
  // A program can name an agent whose home is not among those being read.
  const about = (share: Share) => data.liveById.get(share.agent) ?? share.about
  const known = $derived(usage.shares.map(about).filter((agent) => agent !== null))
  const rest = $derived.by(() => {
    if (!load) return null
    const sum = (of: (share: Share) => number) => load.agents.reduce((sum, share) => sum + of(share), 0)
    return { cpu: Math.max(0, (load.whole.cpu ?? 0) - sum((share) => share.cpu)), memory: Math.max(0, (load.whole.memory?.[0] ?? 0) - sum((share) => share.memory)) }
  })
  const cards = $derived(!!load?.whole.gpu)
  const columns = (cpu: number, memory: number, gpu: number | null) => [
    { text: percent(cpu), tip: 'Of all processors, in the last seconds' },
    { text: bytes(memory), tip: 'Memory in use. What several programs share counts for each of them.' },
    ...(cards ? [{ text: gpu ? percent(gpu) : '–', tip: 'Of the graphics card; told by program on Windows alone' }] : []),
  ]
</script>

<Card pin="list:loaded" {list} title="Who loads this machine" all={() => known.map(write.agent)} n={known.length} says="agents that load this machine">
  {#if load && rest}
    {#each list.all as share (share.agent)}
      {const agent = $derived(about(share))}
      <ShareRow thing="agent:{share.agent}" line={agent ? () => write.agent(agent) : undefined} part={share.cpu / 100} tone={data.toneOf(share.agent)} name={agent ? titleOf(agent) : `No record for agent ${share.agent.slice(0, 8)}`} columns={columns(share.cpu, share.memory, share.gpu)}
        note="{many(share.programs, 'program')}{share.most ? `, most by ${share.most[0]}${share.most[1] > 1 ? ` (${share.most[1]})` : ''}` : ''}">
        {#snippet lead()}<Glyph state={data.liveById.get(share.agent)?.state ?? (agent ? 'ended' : 'unknown')} tone={data.toneOf(share.agent)} />{/snippet}
      </ShareRow>
    {:else}<p class="quiet none">No program here was started by an agent.</p>{/each}
    <ShareRow part={rest.cpu / 100} name="Everything else" note="Programs that no agent started, and those that ended before they were seen" columns={columns(rest.cpu, rest.memory, null)} />
    {#each load.untold as why (why)}<p class="small quiet none">{why}</p>{/each}
  {:else}<Nothing kind="loading" says="Measuring" />{/if}
</Card>

<style>
  .none {
    padding: 8px 12px;
  }
</style>
