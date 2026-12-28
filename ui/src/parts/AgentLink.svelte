<script lang="ts">
  // An agent on a short line, where something else is the matter. One that is known by its id alone is looked up.
  import { data, get, titleOf, type Agent } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { into } from '../lib/route.svelte.ts'
  import { model } from '../lib/words.ts'
  import Account from './Account.svelte'
  import Glyph from './Glyph.svelte'
  import Hold from './Hold.svelte'
  let { id, agent, note, account }: { id: string; agent?: Agent; note?: string; /** Whose agent it was, beside the note. */ account?: { app: string; account: string | null } } = $props()
  let found = $state.raw<Agent | null>(null)
  const one = $derived(agent ?? data.liveById.get(id) ?? (found?.id === id ? found : null))
  $effect(() => {
    if (agent || data.liveById.has(id)) return
    const stop = new AbortController()
    get<{ agent: Agent }>('agent', { id }, stop.signal).then((all) => (found = all.agent), () => {})
    return () => stop.abort()
  })
  $effect(() => {
    if (one) data.name(id, titleOf(one))
  })
  const unknown = $derived({ id, app: 'agent', project: null, name: null, started: null })
</script>

<Hold thing="agent:{id}" line={() => write.agent(one ?? unknown)}>
  <a class="row who" {...into(`agent:${id}`)}><Glyph state={one?.state ?? 'unknown'} /><span class="lines">{one ? titleOf(one) : (data.names.get(id) ?? id)}</span><span class="small quiet push">{note ?? model(one?.model ?? null)}{#if account}{' '}<Account of={account.app} account={account.account} />{/if}</span></a>
</Hold>
