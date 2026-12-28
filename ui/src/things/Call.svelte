<script lang="ts">
  import { data, type Call } from '../lib/data.svelte.ts'
  import { into, to } from '../lib/route.svelte.ts'
  import { thing } from '../lib/things.svelte.ts'
  import { account, lasting, model, whole as time } from '../lib/words.ts'
  import Glyph from '../parts/Glyph.svelte'
  import Head from '../parts/Head.svelte'
  import MemoryLink from '../parts/MemoryLink.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Rich from '../parts/Rich.svelte'
  import TaskRow from '../parts/TaskRow.svelte'

  let { id }: { id: string } = $props()
  const whole = thing<Call>(() => `call/${id}`, () => ({}), () => data.calls)
  const call = $derived(whole.is)
  $effect(() => {
    if (!call) return
    data.name(`call ${id}`, `${call.tool} ${call.name}`)
    if (call.by) data.name(call.agent, call.by)
  })
  const args = $derived.by(() => {
    try {
      return JSON.stringify(JSON.parse(call!.args), null, 2)
    } catch {
      return call?.args ?? ''
    }
  })
  /** The tasks and memories it names: those of the question first, then those of the answer. */
  const named = $derived.by(() => {
    const ids = [...new Set(`${call?.args} ${call?.answer ?? ''}`.match(/\b[a-z]{1,8}-[a-z0-9]{4,6}\b/g))]
    return { tasks: ids.map((id) => data.byId.get(id)).filter((item) => !!item).slice(0, 8), memories: ids.filter((id) => data.memoryById.has(id)).slice(0, 8) }
  })
</script>

{#if whole.wrong}
  <Nothing kind="failed" says={whole.wrong} />
{:else if call}
  <Head state={call.outcome === 'open' ? 'unanswered' : call.outcome} id="call {id}" title="{call.tool} {call.name}" ways={[{ name: 'Its objects', href: to('objects', { from: `call:${id}` }) }]}>
    {#snippet facts()}{time(call.at)}{call.took !== null ? `, answered after ${lasting(call.took)}` : ''}{/snippet}
  </Head>
  <h2>Asked by</h2>
  <div class="rows"><a class="row who" {...into(`agent:${call.agent}`)}><Glyph state={data.liveById.get(call.agent)?.state ?? 'ended'} /><span class="cut">{call.by ?? call.agent}</span><span class="small quiet push">{model(call.model)}, {account(call.app, call.account)}</span></a></div>
  {#if named.tasks.length}<h2>Tasks it names</h2><div class="rows">{#each named.tasks as item (item.id)}<TaskRow {item} />{/each}</div>{/if}
  {#if named.memories.length}<h2>Memories it names</h2><div class="rows">{#each named.memories as id (id)}<MemoryLink {id} />{/each}</div>{/if}
  <h2>What was asked</h2>
  <p class="said code"><Rich text={args} /></p>
  <h2>What was answered</h2>
  {#if call.answer}<p class="said code"><Rich text={call.answer} /></p>{:else}<p class="quiet">{call.outcome === 'open' ? 'No answer is recorded.' : 'The answer was empty.'}</p>{/if}
{:else}
  <Nothing kind="loading" says="Looking it up" />
{/if}
