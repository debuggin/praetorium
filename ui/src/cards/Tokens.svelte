<script lang="ts">
  // The tokens of the last days: output, uncached input and cached input. A click on a name in the legend hides its part.
  import { clock } from '../lib/clock.svelte.ts'
  import { data } from '../lib/data.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import { phone, touch } from '../lib/phone.ts'
  import { PARTS } from '../lib/tones.ts'
  import { brief, briefly, daysOf, keyOf, large, NAMES, THREE, three, total, type Named, type Three } from '../lib/usage.ts'
  import { chosen, DAYS, usage } from '../lib/usage.svelte.ts'
  import { capital, count, dayOf } from '../lib/words.ts'
  import Again from '../parts/Again.svelte'
  import Days from '../parts/Days.svelte'
  import Icon from '../parts/Icon.svelte'
  import Key from '../parts/Key.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Num from '../parts/Num.svelte'
  const used = $derived(usage.used)
  const parts = $derived(used && briefly(three(used.whole)))
  const whole = $derived(large(used ? total(used.whole) : 0))
  const name = (one: Pick<Named, 'name'>) => (one.name === '?' ? 'Account unknown' : data.accountOf(one.name.split('/')[0], one.name.split('/').slice(1).join('/')))
  const days = $derived(
    (used?.days ?? []).map(({ at, of }) => {
      const sum = (part: (one: Named) => number) => of.reduce((sum, one) => sum + part(one), 0)
      const all: Three = { output: sum((one) => three(one.sum).output), uncached: sum((one) => three(one.sum).uncached), cached: sum((one) => three(one.sum).cached) }
      // The folders of one account are one line.
      const own = Map.groupBy(of, name)
      const each = [...own].map(([name, all]) => `${name}: ${THREE.map((part) => brief(all.reduce((sum, one) => sum + three(one.sum)[part], 0))).join(', ')}`)
      const input = `(input ${brief(sum((one) => one.sum.fresh))}, cache writes ${brief(sum((one) => one.sum.written))})`
      const says = [...THREE.map((part) => `${NAMES[part]}: ${brief(all[part])}${part === 'uncached' ? ` ${input}` : ''}`), ...each].join('\n')
      return { at, of: all, says: all.output + all.uncached + all.cached ? `\n${says}` : 'nothing recorded' }
    }),
  )
  const at = $derived(days.findIndex((day) => day.at === chosen.day))
  const since = $derived(at >= 0 ? days[at].at : (days.at(-chosen.range)?.at ?? 0))
  const end = $derived(at >= 0 ? (days[at + 1]?.at ?? Infinity) : Infinity)
  /** Takes what stands in the field, put right, when it is another number of days. */
  function take(field: HTMLInputElement, entered = false) {
    const range = daysOf(field.value, chosen.most, chosen.range)
    field.value = String(range)
    if (range !== chosen.range || (entered && at >= 0)) show(range)
  }
  const show = (range: number) => route.set({ days: range === 7 ? '' : String(range), day: '' })
  /** With a finger one chooses here whose tokens are shown. */
  const accounts = $derived((usage.limits ?? []).map((one) => ({ key: keyOf(one), name: data.accountOf(one.app, one.account) })))
  const label = { account: (value: string) => name({ name: value.split('|')[0] }), model: (value: string) => value, project: (value: string) => value }
</script>

<section class="card tokens" data-move="card tokens">
  <header class="bar">
    <h2>Tokens</h2>
    <div class="choices" role="group" aria-label="Time">
      {#each [1, 7, DAYS] as range (range)}<button class="pill tight" aria-pressed={at < 0 && chosen.range === range} onclick={() => show(range)}>{range === 1 ? 'Today' : `${range} days`}</button>{/each}
    </div>
    <label class={['pill tight days', { on: at < 0 && ![1, 7, DAYS].includes(chosen.range) }]}>
      <input inputmode="numeric" aria-label="Number of days, from 1 to {chosen.most}" value={chosen.range} onfocus={(event) => event.currentTarget.select()} onblur={(event) => take(event.currentTarget)} onkeydown={(event) => event.key === 'Enter' && take(event.currentTarget, true)} />{chosen.range === 1 ? 'day' : 'days'}
    </label>
    {#if at >= 0}<button class="pill tight on" onclick={() => route.set({ day: '' })}>{dayOf(chosen.day)}<Icon name="close" size={12} /></button>{/if}
    {#if touch && accounts.length > 1}
      <select class={['field small', { set: route.ask('account') }]} aria-label="Tokens of which account" value={route.ask('account')} onchange={(event) => route.set({ account: event.currentTarget.value })}>
        <option value="">Tokens of all accounts</option>
        {#each accounts as { key, name }, n (n)}<option value={key}>{name}</option>{/each}
      </select>
    {/if}
    {#each chosen.filters.filter(({ name, value }) => !touch || name !== 'account' || accounts.length < 2 || !accounts.some(({ key }) => key === value)) as { name, value } (name)}<button class="pill tight on" aria-label="Show all again, not {value} alone" onclick={() => route.set({ [name]: '' })}><span class="cut">{value === '?' ? `${capital(name)} unknown` : label[name](value)}</span><Icon name="close" size={12} /></button>{/each}
    <span class="push"></span>
    <Again />
  </header>
  {#if usage.wrong}<Nothing kind="failed" says={usage.wrong} />
  {:else if !used}<Nothing kind="loading" says="Adding up the tokens" />
  {:else}
    <div class="both">
      <div>
        <p class="number"><Num of={whole.value} digits={whole.digits} /></p>
        <p>{whole.word} tokens {at >= 0 ? `on ${dayOf(chosen.day)}` : chosen.range === 1 ? 'today' : `in ${chosen.range} days`}</p>
        <dl class="small quiet">
          {#each THREE as part (part)}<dt>{NAMES[part]}</dt><dd>{parts?.[part]}</dd>{/each}
        </dl>
        <dl class="small quiet"><dt>Answers</dt><dd>{count(used.whole.answers)}</dd></dl>
      </div>
      <div>
        <!-- On a phone the numbers stand right above it, and without them it takes one line. -->
        <Key of={THREE.map((part, n) => [phone.current ? NAMES[part] : `${NAMES[part]} ${parts?.[part]}`, PARTS[n], 'bar', part])} />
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
  .set {
    border-color: var(--line-strong);
    background: var(--raised);
  }
  .days input {
    field-sizing: content;
    min-width: 1.4em;
    padding: 0;
    border: 0;
    border-bottom: 1px solid var(--line-strong);
    background: none;
    color: inherit;
    font: inherit;
    text-align: center;
  }
  .days:focus-within {
    border-color: var(--ink-3);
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
