<script lang="ts">
  import { clock } from '../lib/clock.svelte.ts'
  import { data } from '../lib/data.svelte.ts'
  import { write } from '../lib/reference.ts'
  import { steady } from '../lib/steady.svelte.ts'
  import AgentRow from '../parts/AgentRow.svelte'
  import Nothing from '../parts/Nothing.svelte'
  import Card from './Card.svelte'
  let { project = '' }: { project?: string } = $props()
  const here = $derived(data.live.filter((agent) => !project || agent.project === project))
  const running = $derived(here.filter((agent) => agent.state === 'running').sort((a, b) => (a.updated ?? 0) - (b.updated ?? 0)))
  const list = steady(() => running, (agent) => agent.id, () => project)
  /** Those of whom it isn't known whether they work, because their programs are not seen. */
  const unseen = $derived(data.state?.unseen ? here.filter((agent) => agent.state === 'unknown').length : 0)
  const idle = $derived(here.filter((agent) => agent.state === 'idle').length)
</script>

<Card pin="list:work" {list} title="At work now, the longest silence first" number={unseen && !running.length ? undefined : running.length} all={() => running.map(write.agent)} n={running.length} says="agents at work" link={{ name: 'All agents', href: '#/agents' }}>
  {#snippet about()}{running.length === 1 ? 'agent runs' : 'agents run'}{idle ? `, ${idle} idle` : ''}{unseen ? `, ${unseen} not known` : ''}{/snippet}
  {#each list.all as agent (agent.id)}<AgentRow {agent} now={clock.now} />
  {:else}
    <Nothing kind={data.has.agents ? 'empty' : 'loading'} says={!data.has.agents ? 'Looking who is at work' : data.state?.homes.length ? (data.state.unseen ?? 'No agent is at work.') : 'No home folder of Claude Code, Codex or Antigravity was found on this machine. The file settings.toml can name one.'} />
  {/each}
</Card>
