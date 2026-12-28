<script lang="ts">
  // The tokens of the last days: output, uncached input and cached input. A click on a name in the legend hides its part.
  import { clock } from '../lib/clock.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import { tones } from '../lib/tones.ts'
  import { anew, brief, large, THREE, three, type Named, type Three } from '../lib/usage.ts'
  import { chosen, DAYS, usage } from '../lib/usage.svelte.ts'
  import { app, count, dayOf } from '../lib/words.ts'
  import Again from '../parts/Again.svelte'
  import Days from '../parts/Days.svelte'
  import Icon from '../parts/Icon.svelte'
  import Key from '../parts/Key.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Num from '../parts/Num.svelte'
  const TONES = tones(THREE.length)
  const NAMES = { output: 'Output', uncached: 'Input, uncached', cached: 'Input, cached' }
  const used = $derived(usage.used)
  const total = $derived(large(used ? anew(used.whole) : 0))
  const name = (one: Named) => (one.name === '?' ? 'account unknown' : `${app(one.name.split('/')[0])}, ${one.name.split('/').slice(1).join('/')}`)
  const days = $derived(
    (used?.days ?? []).map(({ at, of }) => {
      const sum = (part: (one: Named) => number) => of.reduce((sum, one) => sum + part(one), 0)
      const all: Three = { output: sum((one) => three(one.sum).output), uncached: sum((one) => three(one.sum).uncached), cached: sum((one) => three(one.sum).cached) }
      const each = of.map((one) => `${name(one)}: ${THREE.map((part) => brief(three(one.sum)[part])).join(', ')}`)
      const parts = `(input ${brief(sum((one) => one.sum.fresh))}, cache writes ${brief(sum((one) => one.sum.written))})`
      const says = [...THREE.map((part) => `${NAMES[part]}: ${brief(all[part])}${part === 'uncached' ? ` ${parts}` : ''}`), ...each].join('\n')
      return { at, of: all, says: all.output + all.uncached + all.cached ? `\n${says}` : 'nothing recorded' }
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
    {#each ['1', '7', String(DAYS)] as range (range)}<button class="pill tight" aria-pressed={at < 0 && chosen.range === range} onclick={() => route.set({ days: range === '7' ? '' : range, day: '' })}>{range === '1' ? 'Today' : `${range} days`}</button>{/each}
    {#if at >= 0}<button class="pill tight on" onclick={() => route.set({ day: '' })}>{dayOf(chosen.day)}<Icon name="close" size={12} /></button>{/if}
    {#each chosen.filters as { name, value } (name)}<button class="pill tight on" aria-label="Show all again, not {value} alone" onclick={() => route.set({ [name]: '' })}><span class="cut">{value === '?' ? `${name} unknown` : label[name](value)}</span><Icon name="close" size={12} /></button>{/each}
    <span class="push"></span>
    <Again />
  </header>
  {#if usage.wrong}<Nothing kind="failed" says={usage.wrong} />
  {:else if !used}<Nothing kind="loading" says="Adding up the tokens" />
  {:else}
    <div class="both">
      <div>
        <p class="number"><Num of={total.value} digits={total.digits} /></p>
        <p>{total.word} new tokens {at >= 0 ? `on ${dayOf(chosen.day)}` : words[chosen.range] ?? ''}</p>
        <dl class="small quiet">
          {#each THREE as part (part)}<dt>{NAMES[part]}</dt><dd>{brief(three(used.whole)[part])}</dd>{/each}
          <dt>Answers</dt><dd>{count(used.whole.answers)}</dd>
        </dl>
      </div>
      <div>
        <Key of={THREE.map((part, n) => [`${NAMES[part]} ${brief(three(used.whole)[part])}`, TONES[n], 'bar', part])} />
        <Days {days} {since} until={end} first={used.first} pick={(day) => route.set({ day: chosen.day === day ? '' : String(day) })} />
      </div>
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
