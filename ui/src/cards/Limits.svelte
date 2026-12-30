<script lang="ts">
  // How much of each account's limits is used, a line for each limit, beside how much of its time is over: an account whose
  // joint lies left of the mark has more room than its time needs. What else is known of it stands in the tooltips.
  import { clock } from '../lib/clock.svelte.ts'
  import { data } from '../lib/data.svelte.ts'
  import { route } from '../lib/route.svelte.ts'
  import { brief, homeKeys, keyOf, percent, span, stands, three, told, total, until, type Allowance, type Limit, type Three } from '../lib/usage.ts'
  import { touch } from '../lib/phone.ts'
  import { usage } from '../lib/usage.svelte.ts'
  import { app, many, when } from '../lib/words.ts'
  import Mark from '../parts/Mark.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Card from './Card.svelte'
  const accounts = $derived(usage.limits?.map((one) => ({ ...one, key: keyOf(one) })) ?? [])
  const own = $derived(route.ask('account'))
  const used = (home: string) => usage.used?.account.all.find((one) => (one.key ?? one.name) === home)?.sum
  /** The tokens of all homes of an account. */
  function spent(key: string) {
    const sums = key.split('|').flatMap((home) => used(home) ?? [])
    const sum = (part: keyof Three) => sums.reduce((all, one) => all + three(one)[part], 0)
    return sums.length ? { tokens: sums.reduce((all, one) => all + total(one), 0), answers: sums.reduce((all, one) => all + one.answers, 0), told: told({ output: sum('output'), uncached: sum('uncached'), cached: sum('cached') }) } : undefined
  }
  const pick = (key: string) => route.set({ account: own === key ? '' : key })
  /** What a limit holds for, where an account has several. */
  const holds = (limit: Limit, all: Limit[]) => (all.length < 2 ? '' : limit.name === 'All models' ? limit.name : limit.name.replace(/ models$/i, ''))
  const resets = (limit: Limit, now: number) => {
    if (limit.until === null) return ''
    return limit.until <= now ? 'Has reset' : `Resets in ${until(limit.until - now).replace(/ days?/, ' d')}`
  }
  const more = (limit: Limit, one: Allowance, now: number) => {
    const { passed } = stands(limit, now)
    return [
      limit.name,
      limit.until !== null && `Resets ${when(limit.until, now)}`,
      passed !== null && `${Math.round(passed)}% of its time is over`,
      `As of ${when(limit.at, now)}`,
      one.why && `Not newer: ${one.why}`,
      limit.about,
    ].filter(Boolean).join('\n')
  }
  const whose = (one: Allowance) =>
    [
      one.limits[0]?.plan && `Plan ${one.limits[0].plan}`,
      ...(one.homes.length > 1 ? [...homeKeys(one).map((key, i) => {
        const sum = used(key)
        return `${one.homes[i]}: ${brief(sum ? total(sum) : 0)} tokens`
      }), 'The limits are those of the account that the command line uses'] : []),
      !data.homes.find((home) => home.app === one.app && home.account === one.account)?.called && `${app(one.app)} does not tell the name of the account`,
      !touch && 'Show the tokens of this account alone',
    ].filter(Boolean).join('\n')
</script>

<Card title="How much of each account is used" whole>
  {#if accounts.length}
    <div class="accounts">
      {#each accounts as one, i (i)}
        {const sum = $derived(spent(one.key))}
        <div class="account" aria-current={own === one.key || undefined}>
          {#snippet name()}<Mark name={one.app} size={16} /><span>{app(one.app).replace(/ Code$/, '')}</span><span class="cut small quiet">{data.nameOf(one.app, one.account)}</span>{/snippet}
          <!-- What a click does here only the pointer is told; for a finger the choice of an account stands at the tokens. -->
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          {#if touch}<span class="name" role="note" tabindex="0" data-tip={whose(one)}>{@render name()}</span>
          {:else}<button class="name" aria-pressed={own === one.key} data-tip={whose(one)} onclick={() => pick(one.key)}>{@render name()}</button>{/if}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <span class="tokens" role="note" tabindex="0" data-tip={sum ? `${sum.told}\n${many(sum.answers, 'answer')}` : 'No answer recorded'}>{sum ? brief(sum.tokens) : usage.used ? '0' : ''}</span>
          {#each one.limits as limit (`${limit.name} ${limit.minutes}`)}
            {const { over, passed } = $derived(stands(limit, clock.now))}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <div class="limit" role="note" tabindex="0" data-tip={more(limit, one, clock.now)}>
              <span class="holds cut">{holds(limit, one.limits)}</span>
              <span class="span quiet">{span(limit)}</span>
              <span class={['track', { over, full: limit.used >= 90 && !over }]}>
                {#if passed !== null}<u style:left="{passed}%"></u>{/if}
                {#if !over}<i style:transform="scaleX({Math.min(1, limit.used / 100)})"></i><b style:left="{Math.min(100, limit.used)}%"></b>{/if}
              </span>
              <span class={['percent', { old: one.why }]}>{over ? '?' : percent(limit.used)}</span>
              <span class="resets small quiet">{resets(limit, clock.now)}</span>
            </div>
          {:else}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <div class="limit" role="note" tabindex="0" data-tip={one.why}><span class="none quiet">Not known</span></div>
          {/each}
        </div>
      {/each}
    </div>
  {:else}
    <Nothing kind={usage.limits ? 'empty' : 'loading'} says={usage.limits && data.state ? 'No home folder of Claude Code, Codex or Antigravity was found on this machine.' : 'Looking which accounts there are'} />
  {/if}
</Card>

<style>
  /* One grid for all accounts, so that their columns line up. */
  .accounts {
    display: grid;
    grid-template-columns: fit-content(170px) fit-content(150px) max-content minmax(60px, 1fr) max-content max-content max-content;
    gap: 6px 14px;
    margin: 0 -10px;
  }
  .account {
    display: grid;
    grid-column: 1 / -1;
    grid-template-columns: subgrid;
    row-gap: 0;
    padding: 2px 10px;
    border-radius: var(--radius-in);
  }
  .account:hover {
    background: var(--raised);
  }
  .account[aria-current] {
    background: var(--raised);
    box-shadow: inset 2px 0 var(--ember);
  }
  .name {
    display: grid;
    grid-row: 1 / span 2;
    grid-column: 1;
    grid-template-columns: 16px minmax(0, 1fr);
    align-items: center;
    align-self: start;
    column-gap: 10px;
    min-width: 0;
    line-height: 22px;
    text-align: left;
  }
  .name .small {
    grid-column: 2;
    line-height: 18px;
  }
  .tokens {
    grid-row: 1;
    grid-column: 7;
    align-self: center;
    text-align: right;
  }
  .limit {
    display: grid;
    grid-column: 2 / 7;
    grid-template-columns: subgrid;
    align-items: center;
    min-height: 24px;
    text-align: left;
  }
  .none {
    grid-column: 1 / -1;
  }
  .percent {
    font-weight: 500;
    text-align: right;
  }
  .old {
    opacity: 0.45;
  }
  .resets {
    white-space: nowrap;
  }
  .track {
    position: relative;
    height: 12px;
    margin: 0 5px;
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
  /* Narrow, the name and the tokens stand above the lines of their account. */
  @container list (max-width: 620px) {
    .accounts {
      grid-template-columns: fit-content(150px) max-content minmax(60px, 1fr) max-content max-content;
    }
    .name {
      grid-row: 1;
      grid-column: 1 / 5;
    }
    .tokens {
      grid-column: 5;
    }
    .limit {
      grid-column: 1 / -1;
      padding-left: 26px;
    }
  }
  /* Narrower still, a limit takes two lines. */
  @container list (max-width: 440px) {
    .accounts {
      grid-template-columns: minmax(0, 1fr) max-content max-content;
    }
    .name {
      grid-column: 1 / 3;
    }
    .tokens {
      grid-column: 3;
    }
    .track,
    .resets {
      grid-row: 2;
    }
    .resets {
      grid-column: 2 / 4;
      text-align: right;
    }
  }
</style>
