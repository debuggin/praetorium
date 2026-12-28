<script lang="ts">
  // The kinds of things alone, and how many links there are between them: one below the other on the one line, with every
  // word in free room to its right.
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
  /** Each kind with its links to others of its own kind, and the link that leads to the kind below it. */
  const rows = $derived([
    { name: 'project', n: data.projects.length, own: '', next: 'holds epics' },
    { name: 'epic', n: epics, own: '', next: `holds ${count(data.tasks.filter((item) => item.place && item.kind !== 'epic').length)}` },
    { name: 'item', n: data.tasks.length - epics, own: `depends on ${count(sum(data.tasks.map((item) => item.needs)))}`, next: `rests on ${count(sum(data.tasks.map((item) => item.memories)))}` },
    { name: 'memory', n: data.memories.length, own: `linked ${count(sum(Object.values(data.links)))}`, next: '' },
    { name: 'agent', n: counts?.agents ?? 0, own: `started ${count(counts?.started ?? 0)}`, next: `made ${count(counts?.calls ?? 0)}` },
    { name: 'call', n: counts?.calls ?? 0, own: '', next: '' },
  ])
  const [H, STEP, L, W] = [28, 54, 14, 104]
</script>

<svg width="232" height={5 * STEP + H + 2} role="img" aria-label="Kinds of things and the links between them">
  <g stroke="var(--line-strong)" stroke-width="1.500" fill="none">
    {#each rows as { own, next }, n (n)}
      {#if next}<path d="M{L + 18} {n * STEP + H + 1}V{(n + 1) * STEP + 1}" />{/if}
      {#if own}<path d="M{L + W} {n * STEP + 9}c14 -3 14 15 0 12" />{/if}
    {/each}
    <!-- From the item past the memories to the agent that has claimed it. -->
    <path d="M{L} {2 * STEP + 15}H8a6 6 0 0 0-6 6V{4 * STEP + 9}a6 6 0 0 0 6 6H{L}" />
  </g>
  {#each rows as { name, n, own, next }, k (name)}
    <rect x={L} y={k * STEP + 1} width={W} height={H} rx="8" fill="var(--card)" stroke="var(--line-strong)" />
    <text x={L + 10} y={k * STEP + 19}>{name}</text><text x={L + W - 10} y={k * STEP + 19} text-anchor="end" class="n">{count(n)}</text>
    {#if own}<text x={L + W + 18} y={k * STEP + 19}>{own}</text>{/if}
    {#if next}<text x={L + 27} y={k * STEP + H + 18}>{next}</text>{/if}
  {/each}
  <text x={L + 1} y={3 * STEP + H + 18}>claimed by {count(data.tasks.filter((item) => item.state === 'claimed').length)}</text>
</svg>

<style>
  svg {
    margin: 8px 0 16px;
  }
  .n {
    fill: var(--ink);
    font-size: 12.5px;
    font-weight: 500;
  }
</style>
