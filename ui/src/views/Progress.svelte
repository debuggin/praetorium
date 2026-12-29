<script lang="ts">
  import { flushSync } from 'svelte'
  import Pin from '../parts/Pin.svelte'
  import { to } from '../lib/route.svelte.ts'
  import { reach } from '../lib/chain.ts'
  import { projects } from '../lib/chosen.svelte.ts'
  import { data } from '../lib/data.svelte.ts'
  import { AT_ONCE, burnDown, course, parted } from '../lib/progress.ts'
  import { keep, route } from '../lib/route.svelte.ts'
  import { capital, count, dayOf, many, when } from '../lib/words.ts'
  import Again from '../parts/Again.svelte'
  import Choice from '../parts/Choice.svelte'
  import Course from '../parts/Course.svelte'
  import Heat from '../parts/Heat.svelte'
  import Key from '../parts/Key.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Num from '../parts/Num.svelte'
  import Pace from '../parts/Pace.svelte'
  import Side, { type Group, type Part } from '../parts/Side.svelte'

  const step = $derived(route.ask('step') === 'week' ? 'week' : 'day')
  const project = $derived(route.ask('project'))
  const epic = $derived(route.ask('epic'))
  const chart = (name: string) => 'chart:' + to(name, { project, epic, step }).slice(2)
  const within = (id: string) => reach(id, (id) => (data.held.get(id) ?? []).map((item) => item.id))
  const scope = $derived.by(() => {
    const items = data.tasks.filter((item) => !project || item.project === project)
    const inside = epic && within(epic)
    return inside ? items.filter((item) => inside.has(item.id)) : items
  })
  const told = $derived(course(scope, step, data.since))
  const line = $derived(burnDown(scope, step, data.since))
  const present = $derived(told.at(-1))
  const work = $derived(scope.filter((item) => item.kind !== 'epic'))
  const { done, left } = $derived(parted(work))
  /** Only whole periods of which all is known make a mean. */
  const last = $derived(told.filter((period) => period.whole).slice(step === 'day' ? -7 : -4))
  const mean = (key: (period: (typeof last)[number]) => number) => (last.length ? last.reduce((sum, period) => sum + key(period), 0) / last.length : 0)
  const pace = $derived(mean((period) => period.done))
  /** What was closed as not needed is no longer left either. */
  const gone = $derived(mean((period) => period.done + period.dropped))
  const opened = $derived(mean((period) => period.opened))
  const now = $derived(step === 'day' ? 'today' : 'this week')
  const unusual = $derived(`${now} until now; no whole ${step} is known yet, so there is no mean`)
  const digits = (n: number) => (n >= 10 ? 0 : 1)
  const outlook = $derived.by(() => {
    if (!left) return 'all is finished'
    if (last.length < 3) return last.length ? `too few whole ${step}s are known to tell how long the rest takes` : unusual
    return gone > opened ? `at this pace what is left takes ${many(Math.ceil(left / (gone - opened)), step)}` : 'no less comes in than is finished, so no end can be told'
  })
  const rate = (n: number) => n.toLocaleString('en', { maximumFractionDigits: digits(n) })
  /** The numbers of the chosen epic, said where it was chosen: its cards may be far above. */
  const brief = $derived(last.length ? `${rate(pace)} finished and ${rate(opened)} opened in a ${step}; ${outlook}` : `${count(present?.done ?? 0)} finished and ${count(present?.opened ?? 0)} opened ${now}; ${outlook}`)

  // The epics as they stand in each other. One that is chosen is told by the cards above the list.
  const epics = $derived.by(() => {
    const found: { id: string; title: string; depth: number; done: number; left: number; all: number }[] = []
    const add = (id: string, title: string, depth: number) => {
      const work = [...within(id)].map((id) => data.byId.get(id)!).filter((item) => item.kind !== 'epic')
      if (work.length) found.push({ id, title, depth, ...parted(work) })
      for (const item of data.held.get(id) ?? []) if (item.kind === 'epic') add(item.id, item.title, depth + 1)
    }
    if (project) for (const item of data.tasks) if (item.kind === 'epic' && item.project === project && !item.place) add(item.id, item.title, 0)
    return found
  })
  const largest = $derived(Math.max(1, ...epics.map((one) => one.all)))
  let page = $state<HTMLElement>()
  /** The row stays where it was clicked, also when the charts above it are of another height for this epic. */
  const pick = (id: string, row: HTMLElement) => {
    const was = row.getBoundingClientRect().top
    route.set({ epic: epic === id ? '' : id })
    flushSync()
    page!.scrollTop += row.getBoundingClientRect().top - was
  }
  const groups = $derived.by((): Group[] => {
    const steps: Part[] = [{ key: 'day', name: 'By day', on: step === 'day', pick: () => route.set({ step: '' }) }, { key: 'week', name: 'By week', on: step === 'week', pick: () => route.set({ step: 'week' }) }]
    return [{ parts: steps }]
  })
</script>

<div class="view">
  <Side name="Progress" {groups} />
  <div class="page scroll" bind:this={page} {@attach keep('page')}>
    {#if data.tasksAway || !data.has.tasks}
      <section class="card wide away"><Nothing kind={data.tasksAway ? 'failed' : 'loading'} says={data.tasksAway ?? 'Asking pensum'} /></section>
    {:else}
      <div class="bar wide"><Choice of={projects()} /><h2>How fast work is finished, and how much is left</h2><Again /></div>
      <section class="card">
        <h2 class="lines">{epic ? data.byId.get(epic)?.title : project || 'All projects'}{#if epic}<Pin source={'task:' + epic} />{/if}</h2>
        <p class="number"><Num of={left} /></p>
        <p class="quiet">left; {count(done)} finished{data.since ? ` since ${dayOf(data.since)}` : ''}</p>
      </section>
      <section class="card">
        {const until = $derived(present?.done ?? 0)}
        <h2>Finished {last.length ? `in a ${step}` : now}</h2>
        <p class="number"><Num of={last.length ? pace : until} digits={last.length ? digits(pace) : 0} /></p>
        <p class="quiet">{last.length ? `Mean of the last ${many(last.length, `whole ${step}`)}; ${now} ${count(until)} until now` : capital(unusual)}</p>
      </section>
      <section class="card">
        <h2>Opened {last.length ? `in a ${step}` : now}</h2>
        <p class="number"><Num of={last.length ? opened : (present?.opened ?? 0)} digits={last.length ? digits(opened) : 0} /></p>
        <p class="quiet">{capital(outlook)}</p>
      </section>
      <section class="card wide">
        <h2>What is left, beside all there is <Pin source={chart('course')} /></h2>
        {#if line.length}<Course periods={line} since={data.since} />{:else}<Nothing kind="empty" says="There is no item here yet." />{/if}
      </section>
      {#if told.length}<section class="card wide"><h2>Finished in each {step}, and opened <Pin source={chart('pace')} /></h2><Pace periods={told} {step} since={data.since} /></section>{/if}
      {#if epics.length}
        <section class="card wide">
          <h2>Epics, and what is left in them</h2>
          <Key of={[['left', 'ink-3', 'bar'], [data.since ? `finished since ${dayOf(data.since)}` : 'finished', 'line-strong', 'bar']]} />
          <div>
            {#each epics as one (one.id)}
              <button class="row epic" aria-current={one.id === epic || undefined} data-move="epic {one.id}" onclick={(event) => pick(one.id, event.currentTarget)}>
                <span class="lines" style:margin-left="{one.depth * 18}px">{one.title}</span>
                <span class="small quiet">{count(one.done)} finished</span>
                <span class="small left">{count(one.left)} left</span>
                <span class="share"><i style:transform="scaleX({one.all / largest})"></i><b style:transform="scaleX({one.left / largest})"></b></span>
              </button>
              {#if one.id === epic}<p class="small quiet brief" style:margin-left="{one.depth * 18}px">{brief}</p>{/if}
            {/each}
          </div>
        </section>
      {/if}
      <section class="card wide heat"><h2>When agents ask the tools, in all projects, the last 90 days <Pin source="chart:heat" /></h2><Heat marks={data.marks} /></section>
      <p class="wide small quiet note">
        Items are counted, large and small alike, because pensum has no estimates. Epics are left out: they end by themselves.
        {#if data.since}Pensum tells what became of its items since {when(data.since)}. What was finished before that is not known: of that time it has only what was still left.{/if}
        More than {AT_ONCE} items made within one minute are an import: they count as there, but not as opened.
      </p>
    {/if}
  </div>
</div>

<style>
  .page {
    display: grid;
    flex: 1;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    grid-auto-rows: max-content;
    align-content: start;
    gap: 12px;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
    padding: 16px 20px;
  }
  .wide {
    grid-column: 1 / -1;
  }
  .away {
    height: 300px;
  }
  .heat {
    height: 230px;
  }
  .epic .lines {
    --n: 4;
  }
  .epic {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 84px 64px minmax(80px, 26%);
    align-items: center;
    gap: 16px;
    width: calc(100% + 24px);
    min-height: 31px;
    margin: 0 -12px;
    padding: 4px 12px;
    border-radius: var(--radius-in);
    content-visibility: auto;
    contain-intrinsic-height: auto 31px;
  }
  .brief {
    padding: 0 0 8px;
  }
  .epic .small {
    text-align: right;
  }
  .share {
    position: relative;
    height: 6px;
  }
  .share i,
  .share b {
    position: absolute;
    inset: 0;
    border-radius: 2px;
    background: var(--line-strong);
    transform-origin: 0 0;
    transition: transform var(--travel) var(--ease);
  }
  .share b {
    background: var(--ink-3);
  }
  .epic[aria-current] .share b {
    background: var(--ember);
  }
  .note {
    max-width: 90ch;
    padding: 0 4px 12px;
  }
  @container place (max-width: 620px) {
    .page {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
