<script lang="ts">
  // How much of each account's limits is used, beside how much of their time is over: an account whose joint lies left of
  // the mark has more room than its time needs.
  import { clock } from '../lib/clock.svelte.ts'
  import { data } from '../lib/data.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import { brief, percent, size, span, stands, until, type Limit } from '../lib/usage.ts'
  import { chosen, usage } from '../lib/usage.svelte.ts'
  import { app, count, when } from '../lib/words.ts'
  import Mark from '../parts/Mark.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Card from './Card.svelte'
  const accounts = $derived(usage.limits?.map((one) => ({ ...one, key: `${one.app}/${one.account}` })) ?? [])
  const own = $derived(route.ask('account'))
  const used = (key: string) => usage.used?.account.all.find((one) => one.name === key)?.sum
  /** Whose limit it is, where an account has several for the same time. */
  const whose = (limit: Limit, all: Limit[]) => (limit.minutes && all.some((one) => one !== limit && one.minutes === limit.minutes) ? `${limit.name}: ` : '')
  const tells = (limit: Limit, now: number) => {
    const { over, passed } = stands(limit, now)
    if (over) return `began anew ${when(limit.until, now)}; nothing was told since`
    const anew = limit.until ? `begins anew ${when(limit.until, now)}, in ${until(limit.until - now)}` : 'when it begins anew is not told'
    return `${anew}${passed === null ? '' : `; ${Math.round(passed)}% of its time is over`}`
  }
</script>

<Card title="How much of each account is used">
  {#each accounts as one (one.key)}
    {const sum = $derived(used(one.key))}
    <button class="row account" aria-pressed={own === one.key} aria-current={own === one.key || undefined} data-tip="Show the tokens of this account alone" onclick={() => route.set({ account: own === one.key ? '' : one.key })}>
      <span class="who_"><Mark name={one.app} size={16} /><span class="two"><span class="lines">{one.account === one.app ? app(one.app) : one.account}</span><span class="small quiet">{one.account === one.app ? '' : app(one.app)}{one.limits[0]?.plan ? `${one.account === one.app ? '' : ', '}plan ${one.limits[0].plan}` : ''}</span></span></span>
      <span class="limits">
        {#each one.limits as limit (`${limit.name} ${limit.minutes}`)}
          {const { over, passed } = $derived(stands(limit, clock.now))}
          <span class="limit">
            <span class="small quiet">{span(limit)}</span>
            <span class={['track', { over, full: limit.used >= 90 && !over }]}>
              {#if passed !== null}<u style:left="{passed}%" data-tip="{Math.round(passed)}% of its time is over"></u>{/if}
              {#if !over}<i style:transform="scaleX({Math.min(1, limit.used / 100)})"></i><b style:left="{Math.min(100, limit.used)}%"></b>{/if}
            </span>
            <span class="percent">{over ? '?' : percent(limit.used)}</span>
            <span class="small quiet says" data-tip={limit.about ?? undefined}>{whose(limit, one.limits)}{tells(limit, clock.now)}<span>, as of {when(limit.at, clock.now)}</span></span>
          </span>
        {:else}
          <span class="limit unknown"><span class="small quiet">limit</span><span class="track"></span><span class="percent quiet">?</span><span class="lines small quiet says" style:--n="4">Unknown: {one.why}</span></span>
        {/each}
        {#if one.limits.length && one.why}<span class="lines small quiet wrong">Not newer: {one.why}</span>{/if}
      </span>
      <span class="tokens">{sum ? brief(size(sum, chosen.cache)) : usage.used ? '0' : ''}<span class="small quiet">{sum ? `${count(sum.answers)} answers` : usage.used ? 'no answer recorded' : ''}</span></span>
    </button>
  {:else}
    <Nothing kind={usage.limits ? 'empty' : 'loading'} says={usage.limits && data.state ? 'No home folder of Claude Code, Codex or Antigravity was found on this machine.' : 'Looking which accounts there are'} />
  {/each}
</Card>

<style>
  .account {
    display: grid;
    grid-template-columns: minmax(0, 170px) minmax(0, 1fr) 96px;
    align-items: center;
    gap: 16px;
    width: calc(100% + 24px);
    margin: 0 -12px;
    padding: 8px 12px;
    border-radius: var(--radius-in);
  }
  .who_ {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .two,
  .limits,
  .tokens {
    display: grid;
    min-width: 0;
  }
  .limits {
    gap: 8px;
  }
  .limit {
    display: grid;
    grid-template-columns: 56px minmax(60px, 1fr) 44px;
    align-items: center;
    gap: 0 12px;
  }
  .wrong {
    padding-left: 68px;
  }
  .says {
    grid-column: 2 / -1;
  }
  .percent,
  .tokens {
    text-align: right;
  }
  .track {
    position: relative;
    height: 12px;
    margin-right: 5px;
  }
  .track::before {
    content: '';
    position: absolute;
    top: 5px;
    left: 0;
    right: 0;
    height: 1.5px;
    background: var(--line-strong);
  }
  .unknown .track::before,
  .track.over::before {
    background: repeating-linear-gradient(90deg, var(--line-strong) 0 5px, transparent 5px 10px);
  }
  .track i {
    position: absolute;
    top: 5px;
    left: 0;
    right: 0;
    height: 2px;
    background: var(--ember);
    transform-origin: 0 0;
    transition: transform var(--travel) var(--ease);
  }
  .track b {
    position: absolute;
    top: 1px;
    width: 10px;
    height: 10px;
    margin-left: -5px;
    border-radius: 50%;
    background: var(--ember);
  }
  .track u {
    position: absolute;
    top: 0;
    width: 1.5px;
    height: 12px;
    background: var(--steel);
  }
  .full i,
  .full b {
    background: var(--red);
  }
  @container list (max-width: 600px) {
    .account {
      grid-template-columns: minmax(0, 1fr) 90px;
      gap: 8px 16px;
    }
    .limits {
      grid-column: 1 / -1;
      grid-row: 2;
    }
  }
</style>
