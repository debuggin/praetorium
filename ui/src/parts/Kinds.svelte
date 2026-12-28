<script lang="ts">
  // The kinds of things alone, and how many links there are between them.
  import { data, get } from '../lib/data.svelte.ts'
  import { count } from '../lib/words.ts'
  type Counts = { agents: number; calls: number; callers: number; started: number; starters: number }
  let counts = $state.raw<Counts | null>(null)
  $effect(() => {
    void data.agents
    get<Counts>('counts').then((all) => (counts = all), console.warn)
  })
  const sum = (all: Iterable<{ length: number }>) => [...all].reduce((sum, one) => sum + one.length, 0)
  const epics = $derived(data.tasks.filter((item) => item.kind === 'epic').length)
  const links = $derived({
    held: data.tasks.filter((item) => item.place && item.kind !== 'epic').length,
    needs: sum(data.tasks.map((item) => item.needs)),
    rests: sum(data.tasks.map((item) => item.memories)),
    claimed: data.tasks.filter((item) => item.state === 'claimed').length,
    linked: sum(Object.values(data.links)),
  })
  const boxes = $derived([
    ['project', 8, 8, data.projects.length], ['epic', 116, 8, epics], ['item', 116, 92, data.tasks.length - epics],
    ['memory', 8, 92, data.memories.length], ['agent', 116, 176, counts?.agents ?? 0], ['call', 8, 176, counts?.calls ?? 0],
  ] as const)
</script>

<svg width="206" height="250" role="img" aria-label="Kinds of things and the links between them">
  <g stroke="var(--line-strong)" stroke-width="1.500" fill="none">
    <path d="M94 26H116M160 44V92M94 110H116M160 128V176M94 194H116" /><path d="M202 100c14-22 -14-22 -14-8M202 184c14-22 -14-22 -14-8M20 92c-8-26 24-26 16 0" transform="translate(-6 0)" />
  </g>
  {#each boxes as [name, x, y, n] (name)}
    <g transform="translate({x} {y})"><rect width="86" height="36" rx="9" fill="var(--card)" stroke="var(--line-strong)" /><text x="10" y="15">{name}</text><text x="10" y="30" class="n">{count(n)}</text></g>
  {/each}
  <g class="on">
    <text x="156" y="62" text-anchor="end">holds {count(links.held)}</text>
    <text x="156" y="146" text-anchor="end">claimed by {count(links.claimed)}</text>
    <text x="8" y="142">rests on {count(links.rests)}</text>
    <text x="34" y="78">linked {count(links.linked)}</text>
    <text x="206" y="75" text-anchor="end">needs {count(links.needs)}</text>
    <text x="206" y="159" text-anchor="end">started {count(counts?.started ?? 0)}</text>
    <text x="8" y="230">made by {count(counts?.callers ?? 0)} of the agents</text>
  </g>
</svg>

<style>
  svg {
    margin: 14px 0 0 2px;
  }
  .n {
    fill: var(--ink);
    font-size: 13px;
    font-weight: 500;
  }
</style>
