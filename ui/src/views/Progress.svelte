<script lang="ts">
  import { reach } from '../lib/chain.ts'
  import { projects } from '../lib/chosen.svelte.ts'
  import { data, finished } from '../lib/data.svelte.ts'
  import { AT_ONCE, course } from '../lib/progress.ts'
  import { keep, route } from '../lib/route.svelte.ts'
  import { many } from '../lib/words.ts'
  import Course from '../parts/Course.svelte'
  import Heat from '../parts/Heat.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Num from '../parts/Num.svelte'
  import Pace from '../parts/Pace.svelte'
  import Side, { type Group, type Part } from '../parts/Side.svelte'

  const step = $derived(route.ask('step') === 'week' ? 'week' : 'day')
  const project = $derived(route.ask('project'))
  const epic = $derived(route.ask('epic'))
  const within = (id: string) => reach(id, (id) => (data.held.get(id) ?? []).map((item) => item.id))
  const scope = $derived.by(() => {
    const items = data.tasks.filter((item) => !project || item.project === project)
    const inside = epic && within(epic)
    return inside ? items.filter((item) => inside.has(item.id)) : items
  })
  const told = $derived(course(scope, step))
  const work = $derived(scope.filter((item) => item.kind !== 'epic'))
  const left = $derived(work.filter((item) => !finished(item)).length)
  const last = $derived(told.periods.slice(step === 'day' ? -7 : -4))
  const mean = (key: (period: (typeof last)[number]) => number) => (last.length ? last.reduce((sum, period) => sum + key(period), 0) / last.length : 0)
  const pace = $derived(mean((period) => period.done + period.dropped))
  const opened = $derived(mean((period) => period.opened))
  const digits = (n: number) => (n >= 10 ? 0 : 1)

  // The epics as they stand in each other: two deep in the menu, all of them in the list below.
  const epics = $derived.by(() => {
    const found: { id: string; title: string; depth: number; done: number; all: number }[] = []
    const add = (id: string, title: string, depth: number) => {
      const work = [...within(id)].map((id) => data.byId.get(id)!).filter((item) => item.kind !== 'epic')
      if (work.length) found.push({ id, title, depth, done: work.filter(finished).length, all: work.length })
      for (const item of data.held.get(id) ?? []) if (item.kind === 'epic') add(item.id, item.title, depth + 1)
    }
    if (project) for (const item of data.tasks) if (item.kind === 'epic' && item.project === project && !item.place) add(item.id, item.title, 0)
    return found
  })
  const pick = (id: string) => route.set({ epic: epic === id ? '' : id })
  const groups = $derived.by((): Group[] => {
    const steps: Part[] = [{ key: 'day', name: 'By day', on: step === 'day', pick: () => route.set({ step: '' }) }, { key: 'week', name: 'By week', on: step === 'week', pick: () => route.set({ step: 'week' }) }]
    const parts = epics.filter((one) => one.depth < 2).map((one) => ({ key: one.id, name: one.title, depth: one.depth, count: one.all - one.done, on: epic === one.id, pick: () => pick(one.id), title: `${one.title}, ${one.all - one.done} left` }))
    return [{ parts: steps }, projects(true), { name: 'Epics', parts }]
  })
</script>

<div class="view">
  <Side name="Progress" {groups} />
  <div class="page scroll" {@attach keep('page')}>
    {#if data.tasksAway || !data.has.tasks}
      <section class="card wide away"><Nothing kind={data.tasksAway ? 'failed' : 'loading'} says={data.tasksAway ?? 'Asking pensum'} /></section>
    {:else}
      <section class="card">
        <h2 class="cut">{epic ? data.byId.get(epic)?.title : project || 'All projects'}</h2>
        <p class="number"><Num of={left} /></p>
        <p class="quiet">left of {many(work.length, 'item')}</p>
      </section>
      <section class="card">
        <h2>Finished in a {step}</h2>
        <p class="number"><Num of={pace} digits={digits(pace)} /></p>
        <p class="quiet">mean of the last {many(last.length, step)}</p>
      </section>
      <section class="card">
        <h2>Opened in a {step}</h2>
        <p class="number"><Num of={opened} digits={digits(opened)} /></p>
        <p class="quiet">{#if !left}all is finished{:else if pace > opened}at this pace what is left takes {many(Math.ceil(left / (pace - opened)), step)}{:else}no less comes in than is finished, so no end can be told{/if}</p>
      </section>
      <section class="card wide">
        <h2>What is left, beside all there is</h2>
        {#if told.periods.length}<Course periods={told.periods} />{:else}<Nothing kind="empty" says="No item here has a time that can be shown." />{/if}
      </section>
      {#if told.periods.length}<section class="card wide"><h2>Finished in each {step}, and opened</h2><Pace periods={told.periods} /></section>{/if}
      {#if epics.length}
        <section class="card wide">
          <h2>Epics</h2>
          <div>
            {#each epics as one (one.id)}
              <button class="row epic" aria-current={one.id === epic || undefined} onclick={() => pick(one.id)}>
                <span class="cut" style:padding-left="{one.depth * 18}px">{one.title}</span>
                <span class="small quiet">{one.done} of {one.all}</span>
                <span class="share"><b style:transform="scaleX({one.done / one.all})"></b></span>
              </button>
            {/each}
          </div>
        </section>
      {/if}
      <section class="card wide heat"><h2>When agents ask the tools, in all projects, the last 90 days</h2><Heat marks={data.marks} /></section>
      <p class="wide small quiet note">
        Items are counted, large and small alike, because pensum has no estimates. Epics are left out: they end by themselves.
        {#if told.unknown}The time of {many(told.unknown, 'item')} is unknown, so {told.unknown === 1 ? 'it is' : 'they are'} left out of the curves: the store has no such time, or more than {AT_ONCE} were made within one minute, which is an import and not work.{/if}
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
    gap: 10px;
    min-width: 0;
    padding: 16px 18px;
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
  .epic {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 84px 180px;
    align-items: center;
    gap: 14px;
    width: calc(100% + 20px);
    height: 31px;
    margin: 0 -10px;
    padding: 0 10px;
    border-radius: 9px;
    content-visibility: auto;
    contain-intrinsic-height: 31px;
  }
  .epic .small {
    text-align: right;
  }
  .share {
    height: 4px;
    border-radius: 9px;
    background: var(--line);
    overflow: hidden;
  }
  .share b {
    display: block;
    height: 100%;
    border-radius: 9px;
    background: var(--ash);
    transform-origin: 0 0;
    transition: transform var(--travel) var(--ease);
  }
  .epic[aria-current] .share b {
    background: var(--ember);
  }
  .note {
    max-width: 90ch;
    padding: 0 4px 10px;
  }
  @container place (max-width: 620px) {
    .page {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
