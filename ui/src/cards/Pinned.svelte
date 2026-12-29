<script lang="ts">
  import { reach } from '../lib/chain.ts'
  import { data, stage } from '../lib/data.svelte.ts'
  import { word } from '../lib/heat.ts'
  import { pinOf } from '../lib/pins.ts'
  import { burnDown, course, parted } from '../lib/progress.ts'
  import { to } from '../lib/route.svelte.ts'
  import Course from '../parts/Course.svelte'
  import Heat from '../parts/Heat.svelte'
  import Pace from '../parts/Pace.svelte'
  import TaskRow from '../parts/TaskRow.svelte'
  import Code from '../views/Code.svelte'
  import Objects from '../views/Objects.svelte'
  import Asked from './Asked.svelte'
  import AtWork from './AtWork.svelte'
  import Card from './Card.svelte'
  import Claimed from './Claimed.svelte'
  import Disks from './Disks.svelte'
  import Finished from './Finished.svelte'
  import Left from './Left.svelte'
  import Listed from './Listed.svelte'
  import Loaded from './Loaded.svelte'
  import Meter from './Meter.svelte'
  import Next from './Next.svelte'
  import PluginCard from './PluginCard.svelte'
  import Speed from './Speed.svelte'

  let { source }: { source: string } = $props()
  const pin = $derived(pinOf(source))
  const item = $derived(pin.kind === 'task' ? data.byId.get(pin.value) : undefined)
  const epic = $derived(item?.kind === 'epic' ? item.id : pin.filter.epic)
  const step = $derived(pin.filter.step === 'week' ? 'week' : 'day')
  const scope = $derived.by(() => {
    const inside = epic && reach(epic, (id) => (data.held.get(id) ?? []).map((one) => one.id))
    return data.tasks.filter((one) => (!pin.filter.project || one.project === pin.filter.project) && (!inside || inside.has(one.id)))
  })
  const work = $derived(scope.filter((one) => one.kind !== 'epic'))
  const progress = $derived({ name: 'Progress', href: to('progress', item ? { project: item.project, epic: item.id } : pin.filter) })
</script>

{#if pin.kind === 'task'}
  <Card title={epic ? 'Epic progress' : 'Task'} needs="tasks" link={epic ? progress : undefined}>
    {#if item}
      <TaskRow {item} />
      {#if epic}
        {const { done, all } = $derived(parted(work))}
        <p>{done} of {all} finished</p>
        {#if work.length}<Course periods={burnDown(scope, 'day', data.since)} since={data.since} />{/if}
      {:else}
        <p class="quiet">{item.project} &middot; {word(stage(item))}</p>
        {#each item.waits as id (id)}
          {const other = $derived(data.byId.get(id))}
          {#if other}<TaskRow item={other} bare />{/if}
        {/each}
      {/if}
    {:else}<p>Cannot find {pin.value}.</p>{/if}
  </Card>
{:else if pin.kind === 'graph' || (pin.kind === 'list' && pin.view === 'code')}
  <Card title={pin.kind === 'graph' ? 'Around ' + pin.filter.from : pin.filter.pattern} link={{ name: 'Open', href: '#/' + pin.value }}>
    <div class="inside">
      {#if pin.kind === 'graph'}<Objects pinned={pin.words} />{:else}<Code pinned={pin.words} />{/if}
    </div>
  </Card>
{:else if pin.kind === 'plugin'}<PluginCard {source} />
{:else if source === 'list:work'}<AtWork />
{:else if source === 'list:claimed'}<Claimed />
{:else if source === 'list:next'}<Next />
{:else if source === 'list:finished'}<Finished />
{:else if source === 'list:loaded'}<Loaded />
{:else if source === 'chart:speed'}<Speed />
{:else if source === 'chart:left'}<Left />
{:else if source === 'chart:asked'}<Asked />
{:else if source === 'chart:disks'}<Disks />
{:else if source === 'chart:heat'}
  <Card title={pin.title} link={progress}><Heat marks={data.marks} /></Card>
{:else if pin.kind === 'chart' && (pin.view === 'cpu' || pin.view === 'memory' || pin.view === 'gpu')}
  <Meter of={pin.view} />
{:else if pin.kind === 'chart'}
  <Card title={pin.title} link={progress} needs="tasks">
    <p class="quiet small">{pin.detail}</p>
    {#if pin.view === 'pace'}<Pace periods={course(scope, step, data.since)} {step} since={data.since} />
    {:else}<Course periods={burnDown(scope, step, data.since)} since={data.since} />{/if}
  </Card>
{:else}
  <Listed {source} />
{/if}

<style>
  .inside { height: 100%; min-height: 160px }
  .inside :global(.view) { height: 100%; display: flex; padding: 0 }
  .inside :global(.bench) { min-width: 0; flex: 1 }
  p { margin-block: 10px }
</style>
