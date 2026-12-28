<script lang="ts">
  // The tokens of the last days. What came from the cache is told apart: it is nearly all, and says little of the work.
  import { clock } from '../lib/clock.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import { brief, large, size, type Named } from '../lib/usage.ts'
  import { chosen, DAYS, usage } from '../lib/usage.svelte.ts'
  import { app, count, dayOf } from '../lib/words.ts'
  import Again from '../parts/Again.svelte'
  import Choice from '../parts/Choice.svelte'
  import Days from '../parts/Days.svelte'
  import Icon from '../parts/Icon.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Num from '../parts/Num.svelte'
  const used = $derived(usage.used)
  const total = $derived(large(used ? size(used.whole, chosen.cache) : 0))
  const name = (one: Named) => (one.name === '?' ? 'account unknown' : `${app(one.name.split('/')[0])}, ${one.name.split('/').slice(1).join('/')}`)
  const days = $derived(
    (used?.days ?? []).map(({ at, of }) => {
      const value = of.reduce((sum, one) => sum + size(one.sum, chosen.cache), 0)
      return { at, value, says: value ? `${brief(value)}\n${of.map((one) => `${name(one)}: ${brief(size(one.sum, chosen.cache))}`).join('\n')}` : 'no tokens' }
    }),
  )
  const at = $derived(days.findIndex((day) => day.at === chosen.day))
  const since = $derived(at >= 0 ? days[at].at : (days.at(-Number(chosen.range))?.at ?? 0))
  const end = $derived(at >= 0 ? (days[at + 1]?.at ?? Infinity) : Infinity)
  const words: Record<string, string> = { '1': 'today', '7': 'in 7 days', [DAYS]: `in ${DAYS} days` }
  const label = { account: (value: string) => value.split('/').slice(1).join('/'), model: (value: string) => value, project: (value: string) => value }
</script>

<section class="card tokens" data-move="card tokens">
  <header class="bar">
    <h2>Tokens</h2>
    <Choice of={used?.project.all.map((one) => ({ key: one.name, name: one.name === '?' ? 'Project unknown' : one.name })) ?? []} />
    {#each ['1', '7', String(DAYS)] as range (range)}<button class="pill tight" aria-pressed={at < 0 && chosen.range === range} onclick={() => route.set({ days: range === '7' ? '' : range, day: '' })}>{range === '1' ? 'Today' : `${range} days`}</button>{/each}
    {#if at >= 0}<button class="pill tight on" onclick={() => route.set({ day: '' })}>{dayOf(chosen.day)}<Icon name="close" size={12} /></button>{/if}
    {#each chosen.filters.filter(({ name }) => name !== 'project') as { name, value } (name)}<button class="pill tight on" aria-label="Remove filter {value}" onclick={() => route.set({ [name]: '' })}><span class="cut">{value === '?' ? `${name} unknown` : label[name](value)}</span><Icon name="close" size={12} /></button>{/each}
    <span class="push"></span>
    <Again />
    <button class="pill tight" aria-pressed={chosen.cache} data-tip="An agent resends its whole conversation with every step, and most of it is read from the cache" onclick={() => route.set({ cache: chosen.cache ? '' : 'with' })}>Include cache reads</button>
  </header>
  {#if usage.wrong}<Nothing kind="failed" says={usage.wrong} />
  {:else if !used}<Nothing kind="loading" says="Loading tokens" />
  {:else}
    <div class="both">
      <div>
        <p class="number"><Num of={total.value} digits={total.digits} /></p>
        <p>{total.word} {chosen.cache ? 'tokens' : 'tokens without cache reads'} {at >= 0 ? `on ${dayOf(chosen.day)}` : words[chosen.range] ?? ''}</p>
        <dl class="small quiet">
          <dt>output</dt><dd>{brief(used.whole.output)}</dd>
          <dt>input</dt><dd>{brief(used.whole.fresh)}</dd>
          <dt>cache writes</dt><dd>{brief(used.whole.written)}</dd>
          <dt>cache reads</dt><dd>{brief(used.whole.cached)}</dd>
          <dt>responses</dt><dd>{count(used.whole.answers)}</dd>
        </dl>
      </div>
      <Days {days} {since} until={end} first={used.first} pick={(day) => route.set({ day: chosen.day === day ? '' : String(day) })} />
    </div>
  {/if}
</section>

<style>
  .tokens {
    min-width: 0;
    min-height: 268px;
    padding: 16px 20px;
  }
  .pill .cut {
    max-width: 200px;
  }
  .both {
    display: grid;
    grid-template-columns: 210px minmax(0, 1fr);
    gap: 32px;
    align-items: end;
  }
  dl {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 1px 12px;
    margin: 12px 0 0;
  }
  dd {
    margin: 0;
    text-align: right;
  }
  @container place (max-width: 620px) {
    .both {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
