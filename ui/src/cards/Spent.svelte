<script lang="ts">
  // What the tokens of the chosen days went to, by one of its sides, the most first.
  import { data, stage, titleOf } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { route } from '../lib/route.svelte.ts'
  import { steady } from '../lib/steady.svelte.ts'
  import { brief, percent, size, type Named } from '../lib/usage.ts'
  import { chosen, usage } from '../lib/usage.svelte.ts'
  import { count, many } from '../lib/words.ts'
  import Glyph from '../parts/Glyph.svelte'
  import Mark from '../parts/Mark.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import ShareRow from '../parts/ShareRow.svelte'
  import Card from './Card.svelte'
  let { by }: { by: 'model' | 'project' | 'task' | 'agent' } = $props()
  const titles = { model: 'By model', project: 'By project', task: 'By task', agent: 'By agent' }
  const unknown = { model: 'Model unknown', project: 'Project unknown', task: 'No task claimed', agent: 'Agent unknown' }
  const told = $derived(usage.used?.[by])
  // What is not known stands last and beside the scale, or it would make all the others small.
  const found = $derived(told && { count: told.count, all: [...told.all.filter((one) => one.name !== '?'), ...told.all.filter((one) => one.name === '?')] })
  const list = steady(() => found?.all ?? [], (one) => one.name, () => JSON.stringify([chosen.filters, chosen.range, chosen.day, chosen.cache]))
  const of = (one: Named) => size(one.sum, chosen.cache)
  const most = $derived(Math.max(1, ...(found?.all ?? []).filter((one) => one.name !== '?').map(of)))
  // Beside the one that is chosen the list still has the others, so the whole is that of the list.
  const whole = $derived(Math.max(1, usage.used ? size(usage.used.whole, chosen.cache) : 0))
  const own = $derived(by === 'model' || by === 'project' ? route.ask(by) : '')
  const task = (one: Named) => (by === 'task' ? data.byId.get(one.name) : undefined)
  const title = (one: Named) => (one.name === '?' ? unknown[by] : by === 'agent' && one.about ? titleOf(one.about) : (task(one)?.title ?? one.name))
  const thing = (one: Named) => (one.name === '?' || by === 'model' || by === 'project' ? undefined : `${by}:${one.name}`)
  function line(one: Named) {
    const item = task(one)
    if (item) return write.task(item)
    return one.about ? write.agent(one.about) : one.name
  }
  const pick = (one: Named) => (by === 'model' || by === 'project' ? () => route.set({ [by]: own === one.name ? '' : one.name }) : undefined)
  const note = (one: Named) => {
    if (by === 'agent' && one.about) return `${one.about.model ?? 'model unknown'}${one.about.project ? `, ${one.about.project}` : ''}`
    return `${by === 'task' && one.name !== '?' ? `${one.name}, ` : ''}${many(one.sum.answers, 'answer')}`
  }
  const lines = $derived((found?.all ?? []).filter((one) => thing(one)))
</script>

<Card {list} title={titles[by]} all={by === 'task' || by === 'agent' ? () => lines.map(line) : undefined} n={lines.length} says="{by}s by the tokens they used, the most first">
  {#each list.all as one (one.name)}
    <ShareRow thing={thing(one)} line={() => line(one)} pick={pick(one)} on={own === one.name} part={one.name === '?' ? null : of(one) / most} hot={by === 'agent' && data.liveById.get(one.name)?.state === 'running'} name={title(one)} note={note(one)}
      columns={[{ text: brief(of(one)), tip: `written by the model ${brief(one.sum.output)}\nread anew ${brief(one.sum.fresh)}\nput into the cache ${brief(one.sum.written)}\nread from the cache ${brief(one.sum.cached)}` }, { text: own && own !== one.name ? '' : percent((of(one) / whole) * 100) }]}>
      {#snippet lead()}
        {#if by === 'agent'}{#if one.about}<Mark name={one.about.app ?? ''} size={14} />{/if}
        {:else if task(one)}<Glyph state={stage(task(one)!)} />{/if}
      {/snippet}
    </ShareRow>
  {:else}<Nothing kind={found ? 'empty' : 'loading'} says={found ? 'No tokens are recorded for this.' : 'Adding up the tokens'} />{/each}
  {#if found && found.count > found.all.length}<p class="small quiet more">and {count(found.count - found.all.length)} more with less each</p>{/if}
</Card>

<style>
  .more {
    padding: 8px 12px 12px;
  }
</style>
